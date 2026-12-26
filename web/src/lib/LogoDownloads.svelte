<!--
  Take the chosen logo with you (SPEC §6.7): its files and those of the small mark, in one of three
  colours, with a preview at the sizes where a logo turns into texture. Nothing is saved without a
  click, and everything is made in the browser. Tests pass their own `toPng` and `save`: jsdom has
  no canvas.
-->
<script lang="ts">
  import type { Ink, LogoFiles } from './logo/engine';
  import {
    fileName,
    fitted,
    LOGO_PIXELS,
    MARK_PIXELS,
    save as saveFile,
    svgBlob,
    toPng as drawPng,
  } from './logo/file';

  let {
    files,
    ready,
    name,
    style,
    toPng = drawPng,
    save = saveFile,
  }: {
    files: LogoFiles;
    /** Whether these are the files of the logo that is chosen now. */
    ready: boolean;
    name: string;
    /** The style's English name. */
    style: string;
    toPng?: (svg: string, width: number, height: number) => Promise<Blob>;
    save?: (file: Blob, name: string) => void;
  } = $props();

  const INKS: { id: Ink; label: string; grounds: ('black' | 'white')[] }[] = [
    { id: 'black', label: 'Black', grounds: ['white'] },
    { id: 'white', label: 'White', grounds: ['black'] },
    { id: 'colour', label: 'Colours of the style', grounds: ['black', 'white'] },
  ];
  const PREVIEWS = [240, 64, 32];

  let inkId = $state<Ink>('black');
  const ink = $derived(INKS.find((i) => i.id === inkId)!);

  type Part = {
    id: 'logo' | 'mark';
    title: string;
    svg: string;
    width: number;
    height: number;
    pixels: number[];
  };
  const parts = $derived<Part[]>([
    {
      id: 'logo',
      title: 'Logo',
      svg: files.logo[inkId],
      width: files.width,
      height: files.height,
      pixels: [LOGO_PIXELS],
    },
    {
      id: 'mark',
      title: 'Small mark',
      svg: files.mark[inkId],
      width: 1,
      height: 1,
      pixels: MARK_PIXELS,
    },
  ]);

  let status = $state('');
  let failed = $state(false);

  /** Saves a part as an SVG, or as a PNG whose longer side has `pixels`. */
  async function take(part: Part, pixels?: number) {
    if (!ready) return;
    const file = fileName({ name, style }, { mark: part.id === 'mark', ink: inkId, pixels });
    failed = false;
    status = '';
    if (pixels) {
      status = 'Making the PNG…';
      try {
        const { width, height } = fitted(part.width, part.height, pixels);
        save(await toPng(part.svg, width, height), file);
      } catch {
        status = '';
        failed = true;
        return;
      }
    } else {
      save(svgBlob(part.svg), file);
    }
    status = `Your browser saves “${file}”.`;
  }

  const source = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
</script>

<section aria-labelledby="take-heading" class="mt-10" data-testid="downloads">
  <h2 id="take-heading" class="ui-heading text-paper">Take it with you</h2>
  <p class="mt-1 max-w-2xl text-muted">
    SVG stays sharp at any size and is right for print. PNG is a picture without a background. The
    small mark is for profile pictures, where a whole logo is too small to read.
  </p>

  <fieldset class="mt-4 min-w-0">
    <legend class="ui-label">Colour</legend>
    <div class="mt-1 flex flex-wrap gap-2">
      {#each INKS as { id, label } (id)}
        <label class="ui-choice flex items-center gap-2">
          <input type="radio" name="logo-ink" value={id} bind:group={inkId} class="dot" />
          {label}
        </label>
      {/each}
    </div>
  </fieldset>

  <div class="mt-4 grid gap-6 lg:grid-cols-2">
    {#each parts as part (part.id)}
      <section aria-labelledby="take-{part.id}" class="min-w-0">
        <h3 id="take-{part.id}" class="text-lg font-semibold text-paper">{part.title}</h3>
        {#each ink.grounds as ground (ground)}
          <div class={['sizes rounded-box', ground, !ready && 'stale']}>
            {#each PREVIEWS as size (size)}
              {@const box = fitted(part.width, part.height, size)}
              <figure>
                <img
                  src={source(part.svg)}
                  width={box.width}
                  height={box.height}
                  alt="{name}, {part.title.toLowerCase()} at {size} pixels, on {ground}"
                />
                <figcaption>{size} px</figcaption>
              </figure>
            {/each}
          </div>
        {/each}
        <div class="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            onclick={() => take(part)}
            aria-disabled={!ready}
            aria-label="{part.title} as SVG"
            class="ui-button"
          >
            SVG
          </button>
          {#each part.pixels as pixels (pixels)}
            <button
              type="button"
              onclick={() => take(part, pixels)}
              aria-disabled={!ready}
              aria-label="{part.title} as PNG, {pixels} px"
              class="ui-button"
            >
              PNG, {pixels} px
            </button>
          {/each}
        </div>
      </section>
    {/each}
  </div>

  <p role="status" class="status mt-3 text-muted">{status}</p>
  {#if failed}
    <p role="alert" class="mt-1 text-base font-medium text-verdict-red-text">
      This browser couldn't make the PNG. Try again, or take the SVG: any drawing program turns it
      into a PNG.
    </p>
  {/if}
  {#if files.thin && ready}
    <p class="mt-3 max-w-2xl text-paper" data-testid="thin">
      <strong>For print:</strong> some lines of this logo are thinner than 0.3 mm on a print 30 cm wide,
      and may break or vanish. Print it larger, or choose another logo.
    </p>
  {/if}
  <p class="mt-3 max-w-2xl text-sm text-muted" data-testid="terms">
    This is not legal advice. We claim no rights in this logo. It was not compared with real logos,
    so another band's may look like it. A logo made by a click may not be protected by copyright.
  </p>
</section>

<style>
  .dot {
    flex: none;
    width: 1rem;
    height: 1rem;
    /* As the text of the choice, which every theme sets apart from its fill. */
    accent-color: currentColor;
  }

  .sizes {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.75rem 1.5rem;
    margin-top: 0.5rem;
    padding: 0.75rem;
  }

  .black {
    background: #000;
  }

  .white {
    background: #fff;
  }

  figure {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    margin: 0;
  }

  /* Reads on black and on white. */
  figcaption {
    color: #767676;
    font-size: 0.875rem;
    line-height: 1.25;
  }

  img {
    max-width: none;
  }

  .stale {
    opacity: 0.5;
  }

  .status {
    min-height: 1.5rem;
    overflow-wrap: anywhere;
  }
</style>
