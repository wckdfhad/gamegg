// Smooth client-side timer interpolation anchored to server_time_ms / phase_ends_at_ms

export class PhaseTimer {
  private anchorLocalMs = 0;
  private anchorRemainingMs = 0;
  private totalPhaseMs = 0;
  private paused = false;
  private lastKey = '';

  sync(
    key: string,
    remainingMs: number,
    phaseMs: number,
    paused: boolean,
    serverTimeMs?: number,
    phaseEndsAtMs?: number | null
  ): void {
    this.totalPhaseMs = Math.max(1, phaseMs);
    this.paused = paused;

    let effectiveRemaining = Math.max(0, remainingMs);
    if (!paused && phaseEndsAtMs != null && serverTimeMs != null && serverTimeMs > 0) {
      // Both server_time_ms and phase_ends_at_ms are in the server's clock domain
      effectiveRemaining = Math.max(0, phaseEndsAtMs - serverTimeMs);
    }

    const now = performance.now();
    if (key !== this.lastKey || paused) {
      this.lastKey = key;
      this.anchorLocalMs = now;
      this.anchorRemainingMs = effectiveRemaining;
    } else {
      // Gently re-anchor if drift > 600ms
      const predicted = Math.max(0, this.anchorRemainingMs - (now - this.anchorLocalMs));
      if (Math.abs(predicted - effectiveRemaining) > 600) {
        this.anchorLocalMs = now;
        this.anchorRemainingMs = effectiveRemaining;
      }
    }
  }

  getRemainingMs(): number {
    if (this.paused) return Math.max(0, this.anchorRemainingMs);
    const elapsed = performance.now() - this.anchorLocalMs;
    return Math.max(0, this.anchorRemainingMs - elapsed);
  }

  getFraction(): number {
    if (this.totalPhaseMs <= 0) return 0;
    return Math.max(0, Math.min(1, this.getRemainingMs() / this.totalPhaseMs));
  }
}
