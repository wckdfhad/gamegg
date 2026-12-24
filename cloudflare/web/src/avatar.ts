import { AVATAR_COLORS, type Avatar } from './protocol';

export function logoSvg(size = 36): string {
  return `<svg width="${size}" height="${size}" viewBox="0 0 64 64" fill="none" aria-hidden="true">
    <rect width="64" height="64" rx="18" fill="#7C5CFF"/>
    <circle cx="22" cy="25" r="5.5" fill="#0C0D15"/>
    <circle cx="42" cy="25" r="5.5" fill="#0C0D15"/>
    <circle cx="32" cy="43" r="7" fill="#0C0D15"/>
  </svg>`;
}

export function avatarSvg(av: Avatar, size = 40): string {
  const fill = AVATAR_COLORS[av.color % AVATAR_COLORS.length] ?? AVATAR_COLORS[0];
  const body = av.body % 4;
  const hat = av.hat % 6;

  let bodyEl = '';
  if (body === 0) {
    // Round
    bodyEl = `<circle cx="32" cy="36" r="18" fill="${fill}"/>`;
  } else if (body === 1) {
    // Tall
    bodyEl = `<rect x="17" y="18" width="30" height="36" rx="15" fill="${fill}"/>`;
  } else if (body === 2) {
    // Star
    bodyEl = `<polygon points="32,14 37.5,26 51,27.5 41,36.5 43.5,50 32,43.5 20.5,50 23,36.5 13,27.5 26.5,26" fill="${fill}" stroke="${fill}" stroke-width="3" stroke-linejoin="round"/>`;
  } else {
    // Cat
    bodyEl = `
      <polygon points="16,28 19,13 28,22" fill="${fill}"/>
      <polygon points="48,28 45,13 36,22" fill="${fill}"/>
      <circle cx="32" cy="36" r="17" fill="${fill}"/>
    `;
  }

  let hatEl = '';
  if (hat === 1) {
    // Cap
    hatEl = `
      <path d="M17 24 C18 14, 46 14, 47 24 Z" fill="#2A2E47"/>
      <rect x="15" y="22" width="38" height="5" rx="2.5" fill="#1B1D2A"/>
    `;
  } else if (hat === 2) {
    // Top hat
    hatEl = `
      <rect x="20" y="7" width="24" height="15" rx="3" fill="#1B1D2A"/>
      <rect x="20" y="18" width="24" height="3" fill="#7C5CFF"/>
      <rect x="14" y="21" width="36" height="4" rx="2" fill="#2A2E47"/>
    `;
  } else if (hat === 3) {
    // Crown
    hatEl = `<polygon points="18,22 20,10 27,16 32,8 37,16 44,10 46,22" fill="#FFC857" stroke="#C9962B" stroke-width="1.5" stroke-linejoin="round"/>`;
  } else if (hat === 4) {
    // Halo
    hatEl = `<ellipse cx="32" cy="12" rx="14" ry="4.5" fill="none" stroke="#FFC857" stroke-width="3"/>`;
  } else if (hat === 5) {
    // Beanie
    hatEl = `
      <path d="M16 25 C17 12, 47 12, 48 25 Z" fill="#FF5D8F"/>
      <rect x="15" y="22" width="34" height="5" rx="2.5" fill="#D93D70"/>
      <circle cx="32" cy="11" r="4" fill="#F2F3F8"/>
    `;
  }

  return `<svg width="${size}" height="${size}" viewBox="0 0 64 64" fill="none" aria-hidden="true">
    ${bodyEl}
    <circle cx="26" cy="34" r="2.8" fill="#0C0D15"/>
    <circle cx="38" cy="34" r="2.8" fill="#0C0D15"/>
    <path d="M27 41 Q32 45 37 41" stroke="#0C0D15" stroke-width="2.4" stroke-linecap="round" fill="none"/>
    ${hatEl}
  </svg>`;
}
