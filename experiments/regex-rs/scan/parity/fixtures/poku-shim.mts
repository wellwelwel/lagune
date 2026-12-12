const noop = () => {};
const swallow = (fn: unknown) => {
  if (typeof fn !== 'function') return;
  try {
    const result = fn();
    if (result instanceof Promise) return result.catch(noop);
  } catch {
    // expected
  }
};
export const strict: any = new Proxy(
  {},
  {
    get: (_target, key) =>
      key === 'throws' || key === 'rejects' ? swallow : noop,
  }
);
export const afterEach = (_fn: unknown): void => {};
export const describe = async (
  _name: string,
  fn: () => unknown
): Promise<void> => {
  await fn();
};
export const it = async (_name: string, fn: () => unknown): Promise<void> => {
  try {
    await fn();
  } catch {
    // assertions fail on the dummy results; only the captured inputs matter
  }
};
