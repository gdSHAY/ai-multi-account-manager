import type { CSSProperties } from 'react';

interface MuseIconProps {
  size?: number;
  style?: CSSProperties;
  className?: string;
}

export function MuseIcon({ size = 20, style, className }: MuseIconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      style={style}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="muse-bg" x1="0" y1="0" x2="64" y2="64" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1996FF" />
          <stop offset="100%" stopColor="#0D47D9" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="16" fill="url(#muse-bg)" />
      <rect x="14" y="14" width="28" height="24" rx="6" fill="#7FE4FC" fillOpacity="0.92" />
      <rect x="22" y="26" width="28" height="24" rx="6" fill="#FFFFFF" />
      <circle cx="31.5" cy="35" r="3.5" fill="#1953CD" />
      <rect x="25.5" y="40.5" width="12" height="5" rx="2.5" fill="#1953CD" />
      <rect x="40" y="33.5" width="6.5" height="2.6" rx="1.3" fill="#3475F5" />
      <rect x="40" y="39" width="6.5" height="2.6" rx="1.3" fill="#3475F5" />
    </svg>
  );
}
