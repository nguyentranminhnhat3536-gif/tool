'use strict';
// Hàng đợi nền + quy trình xử lý 1 bài mới:
//   giành quyền (ghi đĩa) -> chờ ngắn -> dựng cmt -> đăng (retry/backoff) -> like (best-effort)
// Webhook chỉ gọi enqueue() rồi ACK ngay; mọi lệnh gọi Graph chạy ở đây, sau khi đã trả 200 cho Facebook.

const { buildComment } = require('./spintax');
const { hintFor } = require('./graph');

const defaultSleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const summarize = (e) => `${e.kind || 'error'}${e.code !== undefined ? ` #${e.code}` : ''}${e.subcode ? `/${e.subcode}` : ''}`;

function createWorker({ cfg, log, graph, store, templates, vars, rng = Math.random, sleep = defaultSleep, now = Date.now }) {
  const queue = [];
  const stamps = []; // thời điểm các cmt đã đăng — để chặn quá hạn mức/giờ (cầu chì chống lặp/bão cmt)
  let running = 0;
  let stopping = false;
  let lastTemplate;
  let idleWaiters = [];

  function pruneStamps() {
    const hourAgo = now() - 3600000;
    while (stamps.length && stamps[0] < hourAgo) stamps.shift();
  }

  /**
   * Nhận 1 bài. Trả về: 'queued' | 'duplicate' | 'dropped' | 'rejected' | 'error'.
   * Việc "giành quyền" ghi xuống đĩa NGAY tại đây (đồng bộ) nên webhook gửi trùng — kể cả ngay sau restart — không lọt.
   */
  function enqueue(post) {
    const { postId } = post;
    if (stopping) {
      log.warn('post.rejected_shutdown', { post_id: postId });
      return 'rejected';
    }
    let claimed;
    try {
      claimed = store.claim(postId, { item: post.item, post_created: post.createdTime });
    } catch (e) {
      // Không ghi được đĩa => không thể bảo đảm chống trùng => thà bỏ qua còn hơn đăng trùng.
      log.error('post.claim_failed', { post_id: postId, err: e });
      return 'error';
    }
    if (!claimed) {
      const prev = store.get(postId);
      log.info('post.duplicate', { post_id: postId, prev_status: prev && prev.status });
      return 'duplicate';
    }
    if (queue.length >= cfg.maxQueue) {
      store.update(postId, { status: 'failed', error: 'queue_full' });
      log.error('post.queue_full', { post_id: postId, max_queue: cfg.maxQueue });
      return 'dropped';
    }
    queue.push(post);
    log.info('post.queued', { post_id: postId, item: post.item, queue: queue.length });
    pump();
    return 'queued';
  }

  function pump() {
    while (running < cfg.concurrency && queue.length) {
      const post = queue.shift();
      running += 1;
      run(post)
        .catch((e) => {
          try { store.update(post.postId, { status: 'failed', error: 'unhandled' }); } catch { /* đã log bên dưới */ }
          log.error('post.unhandled', { post_id: post.postId, err: e });
        })
        .finally(() => {
          running -= 1;
          pump();
          notifyIdle();
        });
    }
  }

  async function run(post) {
    const { postId } = post;
    const t0 = now();
    if (cfg.commentDelayMs > 0) await sleep(cfg.commentDelayMs); // chờ bài hiển thị xong (ảnh/video xử lý) — không phải để "giả người"

    pruneStamps();
    if (stamps.length >= cfg.maxCommentsPerHour) {
      store.update(postId, { status: 'failed', error: 'hourly_cap' });
      log.error('comment.hourly_cap', {
        post_id: postId,
        cap: cfg.maxCommentsPerHour,
        hint: 'Vượt hạn mức an toàn/giờ — nghi có lặp/lỗi lọc bài; kiểm tra log trước khi nâng MAX_COMMENTS_PER_HOUR.',
      });
      return;
    }

    let built;
    try {
      built = buildComment(templates, vars, { last: lastTemplate, rng });
    } catch (e) {
      store.update(postId, { status: 'failed', error: 'template' });
      log.error('comment.template_error', { post_id: postId, err: e });
      return;
    }
    lastTemplate = built.index;

    if (cfg.dryRun) {
      store.update(postId, { status: 'done', dry_run: true });
      log.info('comment.dry_run', { post_id: postId, template: built.index + 1, message: built.text });
      return;
    }

    let comment;
    try {
      comment = await graph.retrying('comment', () => graph.post(`${postId}/comments`, { message: built.text }), {
        guard: () => graph.findOwnComment(postId),
        ctx: { post_id: postId },
      });
    } catch (e) {
      store.update(postId, { status: 'failed', error: summarize(e), attempts: e.attempts });
      log.error('comment.failed', { post_id: postId, err: e, hint: hintFor(e.kind) });
      return;
    }

    const commentId = comment && comment.id ? String(comment.id) : null;
    stamps.push(now());
    store.update(postId, { status: 'commented', comment_id: commentId, template: built.index + 1 });
    if (commentId) {
      log.info('comment.ok', {
        post_id: postId,
        comment_id: commentId,
        recovered: comment.recovered || undefined,
        template: built.index + 1,
        ms: now() - t0,
        message: built.text,
      });
    } else {
      log.warn('comment.no_id', { post_id: postId, hint: 'Graph trả 200 nhưng không có id — kiểm tra bài trên Page; KHÔNG tự đăng lại để tránh trùng.' });
    }

    const liked = cfg.likePost ? await like(postId) : null;
    store.update(postId, { status: 'done', liked });
  }

  async function like(postId) {
    try {
      await graph.retrying('like', () => graph.post(`${postId}/likes`, {}), { maxAttempts: 3, ctx: { post_id: postId } });
      log.info('like.ok', { post_id: postId });
      return true;
    } catch (e) {
      // Facebook có thể không cho Page tự like bài của mình / thiếu quyền -> chỉ cảnh báo, cmt đã đăng vẫn nguyên.
      log.warn('like.skipped', { post_id: postId, err: e, hint: hintFor(e.kind) || 'Không like được — cmt đã đăng bình thường.' });
      return false;
    }
  }

  function notifyIdle() {
    if (queue.length || running) return;
    const fns = idleWaiters;
    idleWaiters = [];
    fns.forEach((f) => f());
  }

  /** Chờ hàng đợi chạy hết (tối đa timeoutMs). true = đã hết việc. */
  function drain(timeoutMs) {
    if (!queue.length && !running) return Promise.resolve(true);
    return new Promise((resolve) => {
      const done = () => { clearTimeout(timer); resolve(true); };
      const timer = setTimeout(() => {
        idleWaiters = idleWaiters.filter((f) => f !== done);
        resolve(false);
      }, timeoutMs);
      idleWaiters.push(done);
    });
  }

  function stats() {
    pruneStamps();
    return { queued: queue.length, running, comments_last_hour: stamps.length };
  }

  return { enqueue, drain, stop: () => { stopping = true; }, stats };
}

module.exports = { createWorker };
