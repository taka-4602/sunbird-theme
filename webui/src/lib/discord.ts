export const TRACKER = 'https://tracker.vendetta.rocks';

/** Assets live under the Pages base path (e.g. /sunbird-theme/). */
const BASE = import.meta.env.BASE_URL.replace(/\/?$/, '/');
const asset = (path: string) => `${BASE}${path}`;

/** Builds the patcher was checked against, newest first. Newer ones are offered too, and the patcher refuses if its anchors moved. */
export const VERIFIED: readonly number[] = [356207];

export const DENSITIES = [
   { name: 'ldpi', dpi: 120 },
   { name: 'mdpi', dpi: 160 },
   { name: 'hdpi', dpi: 240 },
   { name: 'xhdpi', dpi: 320 },
   { name: 'xxhdpi', dpi: 480 },
   { name: 'xxxhdpi', dpi: 640 },
] as const;

export type Density = (typeof DENSITIES)[number];

export const LANGUAGES = [
   'en',
   'ar',
   'bg',
   'cs',
   'da',
   'de',
   'el',
   'es',
   'fi',
   'fr',
   'hi',
   'hr',
   'hu',
   'id',
   'it',
   'ja',
   'ko',
   'lt',
   'nl',
   'no',
   'pl',
   'pt',
   'ro',
   'ru',
   'sv',
   'th',
   'tr',
   'uk',
   'vi',
   'zh',
] as const;

/** The ABIs with a loader build. The loader goes in first, under its name in the APK. */
export const ABIS = [
   {
      name: 'arm64',
      split: 'config.arm64_v8a',
      libraries: {
         'libplm.so': asset('plugins/libphoenix-android-arm64.so'),
         'libshadowhook_nothing.so': asset('plugins/libshadowhook_nothing-arm64.so'),
      },
   },
   {
      name: 'armv7',
      split: 'config.armeabi_v7a',
      libraries: {
         'libplm.so': asset('plugins/libphoenix-android-armv7.so'),
         'libshadowhook_nothing.so': asset('plugins/libshadowhook_nothing-armv7.so'),
      },
   },
] as const;

export type Abi = (typeof ABIS)[number];

/** A third-party mirror of Discord builds. Each file's SHA-256 comes from its SHA256SUMS. */
export const MIRROR = 'https://dl.redeem.saarland';

export const MIRRORED: Readonly<Record<string, string>> = {
   'android/357200/base.apk': '1f3876502a004bbc7533bd21cf6b724350b191d92d4e3eb907f0a80db7ee9922',
   'android/357200/config.arm64_v8a.apk':
      '51b92e03be15e94bbd5c3fcda5f38a3adfed29b47d36cedcbcfbddb3f2575381',
   'android/357200/config.armeabi_v7a.apk':
      '3f862b5c14c1e3d8a162d7011ee11a4a34be173a14d0afd5fc640dfc7877a362',
   'android/357200/config.de.apk':
      '9b7cd9a097df6f4a3b308e337874bf8cb2ed1a5ffddab7adbfc90733e3279793',
   'android/357200/config.en.apk':
      '921826907f170177ba77d4fcd65696fb5d08ec7399642c568a41a441547d8ed3',
   'android/357200/config.hdpi.apk':
      'b74de9651c5170ddccc91401c2b1382bf168812568f89a0ff6dfa23b90491d32',
   'android/357200/config.xxhdpi.apk':
      '509ccd11e8096ea8b8f9016c424e36f8b47e2614b4a7e9eb11f186af00b9a42e',
};

export const PACKAGE = 'com.discord';
export const SIDE_LABEL = 'Discord Phoenix';
