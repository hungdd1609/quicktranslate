import { useId } from "react";

export interface BrandLogoProps {
  size?: number;
  variant?: "app" | "mark";
  className?: string;
}

/**
 * Unified QuickTranslate Brand Mark ("文 ⇄ A" Dual Translation Tiles).
 * Matches the macOS `.icns` App Icon, macOS Menu Bar template silhouette,
 * and Windows `.ico` / System Tray badge.
 */
export function BrandLogo({
  size = 36,
  variant = "app",
  className,
}: BrandLogoProps) {
  const uid = useId().replace(/:/g, "");
  const bgGradId = `qt-bg-${uid}`;
  const tileGradId = `qt-tile-${uid}`;

  if (variant === "mark") {
    return (
      <svg
        width={size}
        height={size}
        viewBox="0 0 64 64"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        className={className}
        aria-hidden="true"
      >
        <defs>
          <linearGradient id={tileGradId} x1="4" y1="4" x2="36" y2="38" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stopColor="#38A1FF" />
            <stop offset="100%" stopColor="#1B64E8" />
          </linearGradient>
        </defs>
        <rect x="3" y="4" width="34" height="34" rx="8.5" fill={`url(#${tileGradId})`} />
        <text
          x="19"
          y="27"
          textAnchor="middle"
          fill="#FFFFFF"
          fontSize="19"
          fontWeight="700"
          fontFamily="-apple-system, BlinkMacSystemFont, 'PingFang SC', 'Hiragino Sans', sans-serif"
        >
          文
        </text>
        <path
          d="M42.5 11.5Q52 11.5 52.5 21.5M48 18.5L52.8 22.2L56.2 18"
          stroke="#4BE8C4"
          strokeWidth="3.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M21.5 52.5Q12 52.5 11.5 42.5M16 45.5L11.2 41.8L7.8 46"
          stroke="#4BE8C4"
          strokeWidth="3.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <rect
          x="27"
          y="26"
          width="34"
          height="34"
          rx="8.5"
          fill="#FFFFFF"
          stroke="#1B64E8"
          strokeWidth="2"
        />
        <text
          x="44"
          y="50.5"
          textAnchor="middle"
          fill="#1644BE"
          fontSize="21.5"
          fontWeight="800"
          fontFamily="-apple-system, BlinkMacSystemFont, 'Segoe UI', Inter, sans-serif"
        >
          A
        </text>
      </svg>
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 128 128"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={bgGradId} x1="10" y1="8" x2="118" y2="120" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#101B3E" />
          <stop offset="52%" stopColor="#1C45B2" />
          <stop offset="100%" stopColor="#0D8ADB" />
        </linearGradient>
        <linearGradient id={tileGradId} x1="20" y1="20" x2="72" y2="72" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#3DA6FF" />
          <stop offset="100%" stopColor="#2172EC" />
        </linearGradient>
      </defs>
      <rect
        x="4"
        y="4"
        width="120"
        height="120"
        rx="28"
        fill={`url(#${bgGradId})`}
        stroke="rgba(255,255,255,0.24)"
        strokeWidth="2.5"
      />
      <rect
        x="20"
        y="20"
        width="52"
        height="52"
        rx="12"
        fill={`url(#${tileGradId})`}
        stroke="rgba(255,255,255,0.4)"
        strokeWidth="1.5"
      />
      <text
        x="44.5"
        y="53.5"
        textAnchor="middle"
        fill="#FFFFFF"
        fontSize="28"
        fontWeight="700"
        fontFamily="-apple-system, BlinkMacSystemFont, 'PingFang SC', 'Hiragino Sans', sans-serif"
      >
        文
      </text>
      <path
        d="M79 30Q95 30 95.5 46M89 41.5L95.8 47L100.5 40.5"
        stroke="#70F5D1"
        strokeWidth="4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M49 98Q33 98 32.5 82M39 86.5L32.2 81L27.5 87.5"
        stroke="#70F5D1"
        strokeWidth="4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <rect x="56" y="56" width="52" height="52" rx="12" fill="#FFFFFF" />
      <text
        x="82"
        y="92"
        textAnchor="middle"
        fill="#1745BF"
        fontSize="33"
        fontWeight="800"
        fontFamily="-apple-system, BlinkMacSystemFont, 'Segoe UI', Inter, sans-serif"
      >
        A
      </text>
    </svg>
  );
}
