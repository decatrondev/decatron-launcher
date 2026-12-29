// Iconos de trazo (24×24, currentColor), medidos en rem para que crezcan en pantallas grandes. Decorativos: el texto o aria-label dice qué son.
import type { ReactNode } from 'react'

const Svg = ({ children, size = 20 }: { children: ReactNode; size?: number }) => (
  <svg style={{ width: `${size / 16}rem`, height: `${size / 16}rem` }} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {children}
  </svg>
)

export const HomeIcon = () => <Svg><path d="M3 11l9-8 9 8v10H3z" /></Svg>
export const CubeIcon = ({ size }: { size?: number }) => <Svg size={size}><path d="M12 2l9 5v10l-9 5-9-5V7z" /><path d="M3 7l9 5 9-5M12 12v10" /></Svg>
export const SearchIcon = ({ size }: { size?: number }) => <Svg size={size}><circle cx="11" cy="11" r="7" /><path d="M21 21l-5-5" /></Svg>
export const UserIcon = ({ size }: { size?: number }) => <Svg size={size}><circle cx="12" cy="8" r="4" /><path d="M4 21c0-4 4-6 8-6s8 2 8 6" /></Svg>
export const SeriesIcon = ({ size }: { size?: number }) => <Svg size={size}><path d="M5 3v18M5 4h13l-3 4 3 4H5" /></Svg>
export const GearIcon = () => <Svg><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2" /></Svg>
export const PlayIcon = () => <Svg size={18}><path d="M7 4l13 8-13 8z" fill="currentColor" /></Svg>
export const DownloadIcon = () => <Svg size={18}><path d="M12 3v12M7 10l5 5 5-5M4 20h16" /></Svg>

export const MinIcon = () => <Svg size={16}><path d="M5 12h14" /></Svg>
export const MaxIcon = () => <Svg size={14}><rect x="4" y="4" width="16" height="16" rx="1" /></Svg>
export const RestoreIcon = () => <Svg size={14}><rect x="4" y="8" width="12" height="12" rx="1" /><path d="M8 8V4h12v12h-4" /></Svg>
export const CloseIcon = () => <Svg size={16}><path d="M6 6l12 12M18 6L6 18" /></Svg>
export const FolderIcon = () => <Svg size={16}><path d="M3 6h6l2 2h10v11H3z" /></Svg>
export const CheckIcon = () => <Svg size={14}><path d="M5 12l5 5 9-10" /></Svg>
export const BookIcon = ({ size }: { size?: number }) => <Svg size={size}><path d="M4 4h7a3 3 0 013 3v13a2 2 0 00-2-2H4zM20 4h-6a3 3 0 00-3 3" /><path d="M20 4v14h-6" /></Svg>
export const PlusIcon = () => <Svg size={16}><path d="M12 5v14M5 12h14" /></Svg>
export const BackIcon = () => <Svg size={16}><path d="M15 5l-7 7 7 7" /></Svg>
export const UpIcon = () => <Svg size={16}><path d="M12 19V5M6 11l6-6 6 6" /></Svg>
export const DownIcon = () => <Svg size={16}><path d="M12 5v14M6 13l6 6 6-6" /></Svg>
