<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    type: 'laptop' | 'pc' | 'server'
    cpuPct?: number | null
    ramUsedGb?: number | null
    ramTotalGb?: number | null
    gpuPct?: number | null
    tempC?: number | null
    status?: 'online' | 'offline'
    compact?: boolean
  }>(),
  {
    cpuPct: null,
    ramUsedGb: null,
    ramTotalGb: null,
    gpuPct: null,
    tempC: null,
    status: 'online',
    compact: false,
  },
)
</script>

<template>
  <!-- Compact icon mode (sidebar / buttons) -->
  <svg
    v-if="compact"
    viewBox="0 0 64 64"
    class="size-5 shrink-0"
    fill="none"
    xmlns="http://www.w3.org/2000/svg"
  >
    <template v-if="type === 'laptop'">
      <rect x="10" y="12" width="44" height="30" rx="3" fill="url(#alu-c)" />
      <rect x="12.5" y="14.5" width="39" height="25" rx="1.5" fill="url(#scr-c)" />
      <path d="M4 43H60L57 48H7L4 43Z" fill="url(#alu-c)" />
    </template>
    <template v-else>
      <rect x="8" y="10" width="48" height="34" rx="4" fill="url(#alu-c)" />
      <rect x="11" y="13" width="42" height="28" rx="2" fill="url(#scr-c)" />
      <rect x="27" y="44" width="10" height="7" fill="#9ca3af" />
      <rect x="20" y="51" width="24" height="3" rx="1.5" fill="#d1d5db" />
    </template>
    <defs>
      <linearGradient id="alu-c" x1="0" y1="0" x2="64" y2="64" gradientUnits="userSpaceOnUse">
        <stop stop-color="#e5e7eb" />
        <stop offset="1" stop-color="#9ca3af" />
      </linearGradient>
      <linearGradient id="scr-c" x1="12" y1="12" x2="52" y2="44" gradientUnits="userSpaceOnUse">
        <stop stop-color="#1e293b" />
        <stop offset="1" stop-color="#312e81" />
      </linearGradient>
    </defs>
  </svg>

  <!-- Full 3D SVG Device with Live Screen Status -->
  <div v-else class="relative flex items-center justify-center select-none">
    <!-- 3D Front-View Laptop -->
    <svg
      v-if="type === 'laptop'"
      viewBox="0 0 160 120"
      class="h-20 w-24"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
    >
      <!-- Outer aluminum lid -->
      <rect x="22" y="10" width="116" height="78" rx="7" fill="url(#laptop-alu)" />
      <!-- Dark inner bezel -->
      <rect x="25" y="13" width="110" height="72" rx="5" fill="#141418" />
      <!-- Screen glass -->
      <rect x="28" y="16" width="104" height="66" rx="3" fill="url(#device-scr)" />
      <!-- Subtle glass sheen -->
      <path d="M28 16H82L54 82H28V16Z" fill="white" fill-opacity="0.05" />
      <!-- Camera notch -->
      <rect x="74" y="16" width="12" height="3" rx="1.5" fill="#141418" />
      <circle cx="80" cy="17.5" r="0.8" fill="#4b5563" />

      <!-- Live Telemetry Inside Laptop Screen -->
      <circle cx="35" cy="23" r="2.2" :fill="status === 'online' ? '#10b981' : '#71717a'" />
      <text x="40" y="25" fill="#e2e8f0" font-size="6.5" font-family="monospace" font-weight="600">
        {{ status === 'online' ? 'ONLINE' : 'OFFLINE' }}
      </text>
      <text v-if="tempC !== null" x="126" y="25" text-anchor="end" fill="#94a3b8" font-size="6" font-family="monospace">
        {{ tempC }}°C
      </text>

      <!-- CPU bar -->
      <text x="33" y="38" fill="#94a3b8" font-size="5.5" font-family="monospace">CPU</text>
      <rect x="49" y="34" width="56" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="49"
        y="34"
        :width="Math.max(4, Math.round(((cpuPct ?? 0) / 100) * 56))"
        height="4"
        rx="2"
        fill="#38bdf8"
      />
      <text x="126" y="38" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ cpuPct ?? 0 }}%
      </text>

      <!-- RAM bar -->
      <text x="33" y="51" fill="#94a3b8" font-size="5.5" font-family="monospace">RAM</text>
      <rect x="49" y="47" width="56" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="49"
        y="47"
        :width="Math.max(4, Math.round((((ramUsedGb ?? 0) / (ramTotalGb || 1)) * 56)))"
        height="4"
        rx="2"
        fill="#a78bfa"
      />
      <text x="126" y="51" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ ramUsedGb ?? 0 }}G
      </text>

      <!-- GPU bar -->
      <text x="33" y="64" fill="#94a3b8" font-size="5.5" font-family="monospace">GPU</text>
      <rect x="49" y="60" width="56" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="49"
        y="60"
        :width="Math.max(4, Math.round(((gpuPct ?? 0) / 100) * 56))"
        height="4"
        rx="2"
        fill="#34d399"
      />
      <text x="126" y="64" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ gpuPct ?? 0 }}%
      </text>

      <!-- 3D Aluminum Base / Deck -->
      <path d="M8 88H152L144 97H16L8 88Z" fill="url(#laptop-base)" />
      <rect x="64" y="88" width="32" height="2.5" rx="1" fill="#6b7280" />
      <rect x="16" y="97" width="128" height="3" rx="1.5" fill="#6b7280" />

      <defs>
        <linearGradient id="laptop-alu" x1="22" y1="10" x2="138" y2="88" gradientUnits="userSpaceOnUse">
          <stop stop-color="#f3f4f6" />
          <stop offset="0.5" stop-color="#d1d5db" />
          <stop offset="1" stop-color="#9ca3af" />
        </linearGradient>
        <linearGradient id="laptop-base" x1="8" y1="88" x2="152" y2="97" gradientUnits="userSpaceOnUse">
          <stop stop-color="#e5e7eb" />
          <stop offset="0.5" stop-color="#f9fafb" />
          <stop offset="1" stop-color="#9ca3af" />
        </linearGradient>
        <linearGradient id="device-scr" x1="28" y1="16" x2="132" y2="82" gradientUnits="userSpaceOnUse">
          <stop stop-color="#0f172a" />
          <stop offset="1" stop-color="#1e1b4b" />
        </linearGradient>
      </defs>
    </svg>

    <!-- 3D Front-View Desktop PC (Studio Display + Mac Studio / Tower) -->
    <svg
      v-else
      viewBox="0 0 160 120"
      class="h-20 w-24"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
    >
      <!-- Stand neck -->
      <rect x="69" y="80" width="22" height="21" fill="url(#pc-stand)" />
      <!-- Stand base -->
      <rect x="52" y="99" width="56" height="5" rx="2.5" fill="url(#pc-alu)" />
      <rect x="52" y="102.5" width="56" height="2" rx="1" fill="#6b7280" />

      <!-- Monitor aluminum frame -->
      <rect x="16" y="8" width="128" height="75" rx="7" fill="url(#pc-alu)" />
      <!-- Inner dark bezel -->
      <rect x="19" y="11" width="122" height="69" rx="5" fill="#141418" />
      <!-- Screen glass -->
      <rect x="22" y="14" width="116" height="63" rx="3" fill="url(#pc-scr)" />
      <!-- Subtle glass sheen -->
      <path d="M22 14H84L52 77H22V14Z" fill="white" fill-opacity="0.05" />
      <!-- Top camera -->
      <circle cx="80" cy="12.5" r="1" fill="#4b5563" />

      <!-- Live Telemetry Inside PC Monitor -->
      <circle cx="29" cy="21" r="2.2" :fill="status === 'online' ? '#10b981' : '#71717a'" />
      <text x="34" y="23" fill="#e2e8f0" font-size="6.5" font-family="monospace" font-weight="600">
        {{ status === 'online' ? 'ONLINE' : 'OFFLINE' }}
      </text>
      <text v-if="tempC !== null" x="132" y="23" text-anchor="end" fill="#94a3b8" font-size="6" font-family="monospace">
        {{ tempC }}°C
      </text>

      <!-- CPU bar -->
      <text x="27" y="36" fill="#94a3b8" font-size="5.5" font-family="monospace">CPU</text>
      <rect x="44" y="32" width="66" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="44"
        y="32"
        :width="Math.max(4, Math.round(((cpuPct ?? 0) / 100) * 66))"
        height="4"
        rx="2"
        fill="#38bdf8"
      />
      <text x="132" y="36" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ cpuPct ?? 0 }}%
      </text>

      <!-- RAM bar -->
      <text x="27" y="49" fill="#94a3b8" font-size="5.5" font-family="monospace">RAM</text>
      <rect x="44" y="45" width="66" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="44"
        y="45"
        :width="Math.max(4, Math.round((((ramUsedGb ?? 0) / (ramTotalGb || 1)) * 66)))"
        height="4"
        rx="2"
        fill="#a78bfa"
      />
      <text x="132" y="49" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ ramUsedGb ?? 0 }}G
      </text>

      <!-- GPU bar -->
      <text x="27" y="62" fill="#94a3b8" font-size="5.5" font-family="monospace">GPU</text>
      <rect x="44" y="58" width="66" height="4" rx="2" fill="#ffffff" fill-opacity="0.12" />
      <rect
        x="44"
        y="58"
        :width="Math.max(4, Math.round(((gpuPct ?? 0) / 100) * 66))"
        height="4"
        rx="2"
        fill="#34d399"
      />
      <text x="132" y="62" text-anchor="end" fill="#e2e8f0" font-size="5.5" font-family="monospace">
        {{ gpuPct ?? 0 }}%
      </text>

      <!-- Compact 3D Workstation / Mac Studio Box -->
      <rect x="108" y="91" width="38" height="14" rx="3" fill="url(#pc-alu)" />
      <rect x="108" y="91" width="38" height="3.5" rx="2" fill="#f3f4f6" />
      <rect x="113" y="98" width="5" height="2" rx="0.8" fill="#374151" />
      <rect x="120" y="98" width="3" height="2" rx="0.8" fill="#374151" />
      <circle cx="140" cy="99" r="1.2" fill="#10b981" />

      <defs>
        <linearGradient id="pc-alu" x1="16" y1="8" x2="144" y2="83" gradientUnits="userSpaceOnUse">
          <stop stop-color="#f3f4f6" />
          <stop offset="0.5" stop-color="#d1d5db" />
          <stop offset="1" stop-color="#9ca3af" />
        </linearGradient>
        <linearGradient id="pc-stand" x1="80" y1="80" x2="80" y2="101" gradientUnits="userSpaceOnUse">
          <stop stop-color="#9ca3af" />
          <stop offset="1" stop-color="#d1d5db" />
        </linearGradient>
        <linearGradient id="pc-scr" x1="22" y1="14" x2="138" y2="77" gradientUnits="userSpaceOnUse">
          <stop stop-color="#0f172a" />
          <stop offset="1" stop-color="#1e1b4b" />
        </linearGradient>
      </defs>
    </svg>
  </div>
</template>
