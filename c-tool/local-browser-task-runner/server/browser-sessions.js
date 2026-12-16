import { BrowserSessionError } from './browser-adapter.js';

export class BrowserSessions {
  #entries = new Map();
  #shutdown;

  constructor({ adapter }) {
    this.adapter = adapter;
  }

  has(id) {
    return this.#entries.has(id);
  }

  async open(profile, { onClose } = {}) {
    if (this.#shutdown) {
      throw new BrowserSessionError('SESSIONS_SHUTTING_DOWN', 'Browser sessions are shutting down.');
    }
    if (this.has(profile.id)) {
      throw new BrowserSessionError('SESSION_ALREADY_OPEN', 'This profile already has a browser session.');
    }

    const { id } = profile;
    const entry = { onClose };
    this.#entries.set(id, entry);
    entry.opening = Promise.resolve().then(() => this.adapter.open(profile)).then(
      (session) => {
        session.closed.then(() => {
          if (!entry.closing) this.#finish(id, entry);
        });
        return session;
      },
      (error) => {
        this.#entries.delete(id);
        throw error;
      },
    );
    return entry.opening;
  }

  async close(id) {
    const entry = this.#entries.get(id);
    if (!entry) return;

    entry.closing ??= entry.opening.then(async (session) => {
      try {
        await session.close();
        this.#finish(id, entry);
      } catch (error) {
        entry.closing = undefined;
        if (session.isClosed) this.#finish(id, entry);
        throw error;
      }
    }, () => {});
    return entry.closing;
  }

  closeAll() {
    this.#shutdown ??= Promise.allSettled([...this.#entries.keys()].map((id) => this.close(id))).then((results) => {
      const failures = results.filter(({ status }) => status === 'rejected').map(({ reason }) => reason);
      if (failures.length) throw new AggregateError(failures, 'Could not close all browser sessions.');
    });
    return this.#shutdown;
  }

  #finish(id, entry) {
    if (this.#entries.get(id) !== entry) return;
    this.#entries.delete(id);
    try {
      entry.onClose?.();
    } catch {
      console.error('Browser session closed. Its stored status could not be updated.');
    }
  }
}
