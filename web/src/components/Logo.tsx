export const Mark = ({ size = 24 }: { size?: number }) => (
  <svg width={size * (555 / 533)} height={size} viewBox="360 360 555 533" fill="currentColor" aria-hidden="true">
    <path d="M410 360H845L893 408V820L769 710V484H484V769H693L797 893H410L360 843V410Z" />
    <path d="M731 769H797L915 893H838Z" />
  </svg>
)

export const Logo = ({ size = 24 }: { size?: number }) => (
  <svg height={size} viewBox="0 0 402 104" role="img" aria-label="QVM" fill="currentColor">
    <g transform="scale(.195) translate(-360 -360)">
      <path d="M410 360H845L893 408V820L769 710V484H484V769H693L797 893H410L360 843V410Z" />
      <path className="tail" d="M731 769H797L915 893H838Z" />
    </g>
    <g transform="translate(131 92) scale(1.12)">
      <circle cx="42" cy="-35" r="28.6" fill="none" stroke="currentColor" strokeWidth="17.6" />
      <path d="M36-25.5H54L84 7.5H65ZM125.4 0H109.4L79.2-70H96.7L118-20L139.6-70H155.7ZM174.7 0H159.5V-70H172.9L199.1-26.5L224.9-70H238.2L238.4 0H223.2L223.1-42L202.5-7.4H195.2L174.7-41.1Z" />
    </g>
  </svg>
)
