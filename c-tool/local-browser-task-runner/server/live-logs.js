const batchSize = 100;
const heartbeatInterval = 15_000;

function eventFrame(event, id, data) {
  return `id: ${id}\nevent: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
}

export class LiveLogs {
  #clients = new Set();
  #timer;
  #closed = false;

  constructor(db) {
    const rows = `
      SELECT logs.id, logs.timestamp, COALESCE(runs.profile_name, profiles.name, '—') AS profile,
             runs.script, logs.status, logs.message
      FROM logs JOIN runs ON runs.id = logs.run_id
      LEFT JOIN profiles ON profiles.id = runs.profile_id
    `;
    this.recent = db.prepare(`${rows} ORDER BY logs.id DESC LIMIT ?`);
    this.after = db.prepare(`${rows} WHERE logs.id > ? ORDER BY logs.id LIMIT ?`);
    this.latest = db.prepare('SELECT COALESCE(MAX(id), 0) FROM logs').pluck();
  }

  connect(request, response) {
    if (this.#closed || this.#clients.size >= 32) {
      return response.status(503).json({ error: 'LOG_STREAM_UNAVAILABLE' });
    }
    response.set({
      'Content-Type': 'text/event-stream; charset=utf-8',
      'Cache-Control': 'no-store, no-transform',
      'X-Accel-Buffering': 'no',
    });
    if (request.method === 'HEAD') return response.end();

    const lastId = request.get('Last-Event-ID');
    const parsed = /^\d+$/.test(lastId ?? '') ? Number(lastId) : -1;
    const latest = this.latest.get();
    const resume = Number.isSafeInteger(parsed) && parsed >= 0 && parsed <= latest;
    const logs = resume ? [] : this.recent.all(batchSize).reverse();
    const cursor = resume ? parsed : logs.at(-1)?.id ?? 0;
    const client = { response, cursor, lastWrite: Date.now() };

    response.once('close', () => this.#remove(client));
    this.#clients.add(client);
    response.flushHeaders();
    response.write('retry: 1200\n\n');
    if (!resume) response.write(eventFrame('snapshot', cursor, { logs }));
    this.#send(client, latest);
    this.#timer ??= setInterval(() => this.#poll(), 250).unref();
  }

  close() {
    this.#closed = true;
    clearInterval(this.#timer);
    this.#timer = undefined;
    for (const { response } of this.#clients) response.end();
    this.#clients.clear();
  }

  #remove(client) {
    this.#clients.delete(client);
    if (this.#clients.size === 0) {
      clearInterval(this.#timer);
      this.#timer = undefined;
    }
  }

  #send(client, latest) {
    const { response } = client;
    if (response.destroyed || response.writableEnded || response.writableNeedDrain) return;
    // #poll runs four times a second, so skip the log join while this client already holds the newest row.
    const fresh = client.cursor < latest ? this.after.all(client.cursor, batchSize) : [];
    for (const log of fresh) {
      client.cursor = log.id;
      client.lastWrite = Date.now();
      if (!response.write(eventFrame('log', log.id, log))) return;
    }
    if (Date.now() - client.lastWrite >= heartbeatInterval) {
      response.write(': heartbeat\n\n');
      client.lastWrite = Date.now();
    }
  }

  #poll() {
    const latest = this.latest.get();
    for (const client of this.#clients) {
      try {
        this.#send(client, latest);
      } catch {
        client.response.destroy();
        this.#remove(client);
      }
    }
  }
}
