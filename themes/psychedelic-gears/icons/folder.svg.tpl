<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="folderBack" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{{ surface_container }}" stop-opacity="1"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.48"/>
    </linearGradient>
    <linearGradient id="folderBody" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{{ primary }}" stop-opacity="0.96"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.72"/>
    </linearGradient>
  </defs>
  <path d="M6 16c0-3.3 2.7-6 6-6h13.5c1.9 0 3.7.9 4.8 2.4l2.7 3.6H52c3.3 0 6 2.7 6 6v28c0 3.3-2.7 6-6 6H12c-3.3 0-6-2.7-6-6V16z" fill="url(#folderBack)"/>
  <rect x="6" y="21" width="52" height="35" rx="6" fill="url(#folderBody)"/>
  <rect x="10" y="24" width="44" height="2" rx="1" fill="{{ surface_container }}" fill-opacity="0.28"/>
</svg>
