// Server-side admission only. No HTTP endpoint, timers while idle or app dependency.
export class ResolverPool {
  #active = 0;
  #queue = [];
  #pending = new Map();
  #cache = new Map();
  constructor({concurrency = 2, queueLimit = 16, cacheLimit = 128,
    successTtl = 60000, failureTtl = 15000, now = Date.now} = {}) {
    for (const value of [concurrency, queueLimit, cacheLimit]) {
      if (!Number.isSafeInteger(value) || value < 1) throw Error('Invalid pool limit');
    }
    for (const value of [successTtl, failureTtl]) {
      if (!Number.isFinite(value) || value < 0) throw Error('Invalid cache lifetime');
    }
    Object.assign(this, {concurrency, queueLimit, cacheLimit, successTtl, failureTtl, now});
  }
  resolve(key, job) {
    const pending = this.#pending.get(key);
    if (pending) return pending;
    const cached = this.#cache.get(key);
    if (cached && cached.until > this.now()) {
      return cached.error ? Promise.reject(cached.error) : Promise.resolve(cached.value);
    }
    this.#cache.delete(key);
    if (this.#active >= this.concurrency && this.#queue.length >= this.queueLimit) {
      return Promise.reject(Error('Audio resolver busy'));
    }
    let accept, reject;
    const result = new Promise((yes, no) => { accept = yes; reject = no; });
    this.#pending.set(key, result);
    const run = async () => {
      this.#active++;
      try {
        const value = await job();
        this.#remember(key, {value, until: this.now() + this.successTtl});
        accept(value);
      } catch (cause) {
        // Never retain stderr, source URLs or provider authorization responses.
        const error = Error(cause?.message === 'Audio source restricted'
          ? 'Audio source restricted' : 'Audio resolution failed');
        this.#remember(key, {error, until: this.now() + this.failureTtl});
        reject(error);
      } finally {
        this.#pending.delete(key);
        this.#active--;
        this.#queue.shift()?.();
      }
    };
    if (this.#active < this.concurrency) void run();
    else this.#queue.push(run);
    return result;
  }
  #remember(key, entry) {
    this.#cache.delete(key);
    this.#cache.set(key, entry);
    while (this.#cache.size > this.cacheLimit) this.#cache.delete(this.#cache.keys().next().value);
  }
}
