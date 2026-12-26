/** Every font the site ships, made at build time by `font-licences.ts`. */
declare module 'virtual:font-licences' {
  const fonts: import('../font-licences').FontLicence[];
  export default fonts;
}
