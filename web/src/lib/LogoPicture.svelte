<!--
  A logo as a picture: the engine's SVG in one colour, as an image, so that nothing in it can run
  or become markup of the page. It fills the width it is given, or the box where that is lower.
-->
<script lang="ts">
  let {
    svg,
    width,
    height,
    label,
    ink = 'white',
    stale = false,
  }: {
    svg: string;
    width: number;
    height: number;
    label: string;
    ink?: 'white' | 'black';
    /** An older drawing, shown until the new one is there. */
    stale?: boolean;
  } = $props();

  const src = $derived(
    `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg.replace('currentColor', ink))}`,
  );
</script>

<img {src} {width} {height} alt={label} class:stale />

<style>
  img {
    width: 100%;
    height: auto;
    max-height: 100%;
    object-fit: contain;
  }

  .stale {
    opacity: 0.5;
  }
</style>
