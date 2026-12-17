let chain: Promise<void> = Promise.resolve();
let timer: ReturnType<typeof setTimeout> | null = null;
let pending: (() => Promise<void>) | null = null;

function enqueue(task: () => Promise<void>): Promise<void> {
  const run = chain.then(task, task);
  chain = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

export function scheduleVisitWrite(task: () => Promise<void>): void {
  pending = task;
  if (timer) {
    clearTimeout(timer);
  }
  timer = setTimeout(() => {
    timer = null;
    const next = pending;
    pending = null;
    if (next) {
      void enqueue(next);
    }
  }, 400);
}

export function flushVisitWrite(task: () => Promise<void>): Promise<void> {
  if (timer) {
    clearTimeout(timer);
    timer = null;
  }
  pending = null;
  return enqueue(task);
}
