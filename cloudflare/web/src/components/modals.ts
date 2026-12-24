export type RoomModalKind = 'pause' | 'resume' | 'leave' | null;

export function renderRoomModalsHtml(open: RoomModalKind, timeStr: string, inGame: string | null): string {
  const leaveWarning =
    inGame === 'draw' || inGame === 'phone'
      ? 'Warning: your unfinished drawing will be lost and the chain may break for the others.'
      : inGame === 'mafia'
      ? 'Your seat stays saved until the disconnect timeout if you want to rejoin.'
      : 'You will leave the party lobby.';

  return `
    <div class="modal" id="m-pause" ${open === 'pause' ? '' : 'hidden'}>
      <div class="modal-card pause" role="dialog" aria-modal="true" aria-labelledby="t-pause">
        <h2 id="t-pause">Game paused</h2>
        <p>The timer is stopped at ${timeStr} for everyone.</p>
        <div class="modal-actions">
          <button type="button" class="btn btn-lg btn-primary" data-modal-action="confirm-resume">Resume game</button>
          <button type="button" class="btn btn-lg btn-danger" data-modal-action="open-leave">Leave room</button>
        </div>
      </div>
    </div>
    <div class="modal" id="m-resume" ${open === 'resume' ? '' : 'hidden'}>
      <div class="modal-card resume" role="dialog" aria-modal="true" aria-labelledby="t-resume">
        <h2 id="t-resume">Resume the game?</h2>
        <p>The timer restarts for all players.</p>
        <div class="modal-actions">
          <button type="button" class="btn btn-lg btn-good" data-modal-action="confirm-resume">Resume now</button>
          <button type="button" class="btn btn-lg btn-secondary" data-modal-action="close-modal">Stay paused</button>
        </div>
      </div>
    </div>
    <div class="modal" id="m-leave" ${open === 'leave' ? '' : 'hidden'}>
      <div class="modal-card leave" role="dialog" aria-modal="true" aria-labelledby="t-leave">
        <h2 id="t-leave">Leave the room?</h2>
        <p>${leaveWarning}</p>
        <div class="modal-actions">
          <button type="button" class="btn btn-lg btn-secondary" data-modal-action="close-modal">Stay in game</button>
          <button type="button" class="btn btn-lg btn-danger" data-modal-action="confirm-leave">Leave room</button>
        </div>
      </div>
    </div>
  `;
}
