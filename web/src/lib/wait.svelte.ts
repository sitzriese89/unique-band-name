// The wait after a refused check (SPEC §8.2), counting down. The limit is the visitor's, so one
// wait holds back every check of a page. Create it while a component is set up.

export class Wait {
  /** Seconds until the next check may be asked for, `null` without a wait. */
  left = $state<number | null>(null);
  readonly waiting = $derived(this.left !== null && this.left > 0);

  constructor() {
    $effect(() => {
      if (!this.waiting) return;
      const timer = setInterval(() => {
        if (this.left !== null) this.left -= 1;
      }, 1000);
      return () => clearInterval(timer);
    });
  }

  /** A check was refused for this many seconds. */
  limit(seconds: number) {
    this.left = Math.max(this.left ?? 0, seconds);
  }
}
