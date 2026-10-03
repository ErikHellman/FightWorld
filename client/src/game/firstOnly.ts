/** Wraps a callback so only its first call goes through. */
export function firstOnly<T>(fn: (arg: T) => void): (arg: T) => void {
  let called = false;
  return (arg) => {
    if (called) return;
    called = true;
    fn(arg);
  };
}
