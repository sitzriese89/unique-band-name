<!--
  The logo page (`/logo`, SPEC §6.7): a name, a style, a slider and six logos, one of them chosen
  and shown large. It asks no server: the engine draws in a worker (ADR-58).

  The page asks the engine for one logo at a time and picks the next one only when that answer is
  there, by what it wants to show then. So a dragged slider or a new name never queues up work,
  and an answer to an older question is dropped. The styles and their names come from the engine;
  a chooser with pictures of the name appears once it has more than one.

  The route passes the URL's name, style, seed and slider and `navigate`; tests pass their own
  `createEngine`.
-->
<script lang="ts">
  import { resolve } from '$app/paths';
  import { tick, untrack } from 'svelte';
  import {
    startEngine,
    type DrawRequest,
    type Drawing,
    type LogoEngine,
    type LogoStyle,
  } from './logo/engine';
  import { LOGOS, MAX_SEED, MIDDLE, logoQuery } from './logo/url';
  import LogoPicture from './LogoPicture.svelte';
  import { MAX_NAME_LENGTH } from './paths';

  let {
    name: urlName = '',
    style: urlStyle = '',
    seed: urlSeed = 0,
    slider: urlSlider = MIDDLE,
    navigate = () => {},
    createEngine = startEngine,
  }: {
    name?: string;
    style?: string;
    /** The seed of the chosen logo. */
    seed?: number;
    /** In per cent. */
    slider?: number;
    /** Puts what the page shows in the URL, as a new history entry with `push`. */
    navigate?: (path: string, how: { push: boolean }) => unknown;
    createEngine?: () => LogoEngine;
  } = $props();

  // What the page shows. The controls override the URL until it has followed; going back or
  // forward brings the URL's values back.
  let name = $derived(urlName);
  let field = $derived(urlName);
  let styleId = $derived(urlStyle);
  let seed = $derived(urlSeed);
  let slider = $derived(urlSlider);
  /** "Draw" was pressed without a name. */
  let blank = $state(false);

  let engine = $state.raw<LogoEngine | null>(null);
  let broken = $state(false);
  let drawing = $state(false);
  let styles = $state.raw<LogoStyle[]>([]);
  const style = $derived(styles.find((s) => s.id === styleId) ?? styles[0]);
  const first = $derived(seed - (seed % LOGOS));
  const places = Array.from({ length: LOGOS }, (_, i) => i);

  type Answer = { request: DrawRequest; drawing: Drawing };
  /** The answers for the six places, and for the pictures of the styles. */
  let logos = $state.raw<(Answer | undefined)[]>([]);
  let pictures = $state.raw<Record<string, Answer | undefined>>({});

  const request = (styleOf: string, seedOf: number): DrawRequest => ({
    name,
    style: styleOf,
    seed: seedOf,
    slider: slider / 100,
  });
  const same = (a: DrawRequest | undefined, b: DrawRequest) =>
    a?.name === b.name && a.style === b.style && a.seed === b.seed && a.slider === b.slider;

  /** What to show in a place: its answer, `stale` while only the slider has moved on. */
  function shown(answer: Answer | undefined, wanted: DrawRequest) {
    if (!answer || answer.drawing.kind !== 'logo') return null;
    const { name: of, style: in_, seed: from } = answer.request;
    if (of !== wanted.name || in_ !== wanted.style || from !== wanted.seed) return null;
    return { ...answer.drawing, stale: !same(answer.request, wanted) };
  }

  /** Why the style can't draw the name. It holds for every seed and slider. */
  const refusal = $derived.by(() => {
    const answer = logos.find((a) => a && a.request.name === name && a.request.style === style?.id);
    return answer && answer.drawing.kind !== 'logo' ? answer.drawing : null;
  });

  /** The next thing to draw, the chosen logo first, or nothing when all is there. */
  function next() {
    if (name === '' || !style) return;
    if (!refusal) {
      const chosen = seed - first;
      for (const place of [chosen, ...places.filter((i) => i !== chosen)]) {
        const wanted = request(style.id, first + place);
        if (!same(logos[place]?.request, wanted)) return { wanted, place };
      }
    }
    if (styles.length > 1) {
      for (const other of styles) {
        const wanted = request(other.id, first);
        if (!same(pictures[other.id]?.request, wanted)) return { wanted, place: null };
      }
    }
  }

  /** The engine whose questions are being asked. */
  let asking: LogoEngine | null = null;

  async function draw() {
    const current = engine;
    if (!current || broken || asking === current) return;
    asking = current;
    try {
      if (styles.length === 0) styles = await current.styles();
      for (let job = next(); job && engine === current; job = next()) {
        drawing = true;
        const answer = { request: job.wanted, drawing: await current.draw(job.wanted) };
        if (engine !== current) return;
        // Asked again: the page may want something else by now.
        const { place, wanted } = job;
        const still = request(place === null ? wanted.style : (style?.id ?? ''), wanted.seed);
        if (!same(wanted, still) || (place !== null && wanted.seed !== first + place)) continue;
        if (place === null) pictures = { ...pictures, [wanted.style]: answer };
        else logos = places.map((i) => (i === place ? answer : logos[i]));
      }
      drawing = false;
    } catch {
      if (engine !== current) return;
      broken = true;
      drawing = false;
      current.close();
    } finally {
      if (asking === current) asking = null;
    }
  }

  /** Starts the engine, also again after it failed. */
  function start() {
    engine?.close();
    broken = false;
    drawing = false;
    engine = createEngine();
  }

  $effect(() => {
    untrack(start);
    return () => engine?.close();
  });

  $effect(() => {
    // What a new question depends on.
    void [engine, name, style, seed, slider];
    untrack(draw);
  });

  function update({ push }: { push: boolean }) {
    if (name === '') return;
    navigate(`/logo${logoQuery({ name, style: style?.id ?? '', seed, slider })}`, { push });
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const typed = field.trim();
    blank = typed === '';
    if (blank || typed === name) return;
    name = typed;
    seed = 0;
    update({ push: true });
  }

  function chooseStyle(id: string) {
    styleId = id;
    update({ push: false });
  }

  let large = $state<HTMLElement>();

  async function choose(place: number) {
    seed = first + place;
    update({ push: false });
    await tick();
    // jsdom has no `scrollIntoView`.
    large?.scrollIntoView?.({ block: 'nearest' });
  }

  function sixMore() {
    seed = first + LOGOS > MAX_SEED ? 0 : first + LOGOS;
    update({ push: true });
  }

  const problem = $derived.by(() => {
    if (blank) return 'Type a name first.';
    switch (refusal?.kind) {
      case 'empty':
        return 'Type a name first.';
      case 'too-long':
        return `That name is too long to draw. Use up to ${MAX_NAME_LENGTH} characters.`;
      case 'missing-letter': {
        const other = styles.length > 1 ? ', or choose another style' : '';
        return `${style?.name} has no letter for “${refusal.letter}”. Change or leave out that letter${other}.`;
      }
      default:
        return '';
    }
  });

  const label = (place: number) => `${name}, ${style?.name}, logo ${place + 1} of ${LOGOS}`;
  const chosen = $derived(style ? shown(logos[seed - first], request(style.id, seed)) : null);
  const here = $derived(
    style ? places.map((i) => shown(logos[i], request(style.id, first + i))) : [],
  );
</script>

<svelte:head>
  <title>Make a logo — Unique Band Name</title>
</svelte:head>

<main class="mx-auto max-w-5xl px-5 py-10 sm:px-8 sm:py-16">
  <h1 class="ui-title text-headline">Make a logo</h1>
  <p class="mt-4 max-w-2xl text-lg text-muted">
    Type your band's name and choose a logo. It is drawn right here in your browser.
  </p>

  <form onsubmit={submit} novalidate class="mt-8 flex flex-col items-start gap-4">
    <div class="w-full">
      <label for="logo-name" class="ui-label">Band name</label>
      <input
        id="logo-name"
        type="text"
        bind:value={field}
        oninput={() => (blank = false)}
        maxlength={MAX_NAME_LENGTH}
        autocomplete="off"
        spellcheck="false"
        enterkeyhint="go"
        aria-invalid={problem ? 'true' : undefined}
        aria-describedby={problem ? 'logo-problem' : undefined}
        class="ui-field ui-field-entry mt-1 w-full px-4 py-3 text-input"
      />
      {#if problem}
        <p id="logo-problem" role="alert" class="mt-2 text-base font-medium text-verdict-red-text">
          {problem}
        </p>
      {/if}
    </div>
    <button type="submit" class="ui-button-main">Draw</button>
  </form>

  {#if broken}
    <section
      aria-labelledby="engine-failed"
      class="mt-10 flex flex-col items-start gap-3"
      data-testid="engine-failed"
    >
      <h2 id="engine-failed" class="ui-heading text-verdict-red-text">Can't draw logos</h2>
      <p class="text-xl text-paper">
        The drawing part of this page didn't load, or this browser can't run it (WebAssembly).
      </p>
      <button type="button" onclick={start} class="ui-button">Try again</button>
    </section>
  {:else}
    {#if styles.length > 1 && name !== ''}
      <fieldset class="mt-8">
        <legend class="ui-label">Style</legend>
        <div class="mt-1 flex flex-wrap gap-2" data-testid="styles">
          {#each styles as other (other.id)}
            {@const picture = shown(pictures[other.id], request(other.id, first))}
            {@const answer = pictures[other.id]}
            <label class="ui-choice style">
              <input
                type="radio"
                name="logo-style"
                value={other.id}
                checked={style?.id === other.id}
                onchange={() => chooseStyle(other.id)}
                class="sr-only"
              />
              <span class="ground sample">
                {#if picture}
                  <LogoPicture {...picture} label="{name} in {other.name}" />
                {:else if answer?.request.name === name && answer.drawing.kind !== 'logo'}
                  <span class="text-center text-sm">Can't draw this name</span>
                {/if}
              </span>
              {other.name}
            </label>
          {/each}
        </div>
      </fieldset>
    {/if}

    <div class="mt-8 max-w-xl">
      <label for="logo-slider" class="ui-label">From readable to extreme</label>
      <input
        id="logo-slider"
        type="range"
        min="0"
        max="100"
        step="5"
        value={slider}
        oninput={(e) => (slider = e.currentTarget.valueAsNumber)}
        onchange={() => update({ push: false })}
        aria-valuetext="{slider} of 100"
        class="slider mt-2 w-full cursor-pointer"
      />
      <div class="flex justify-between text-sm text-muted" aria-hidden="true">
        <span>Readable</span>
        <span>Extreme</span>
      </div>
    </div>

    <p role="status" class="state mt-4 text-muted">
      {#if drawing || (!style && name !== '')}
        Drawing…
      {:else if name !== '' && !refusal}
        <span class="sr-only">Six logos of {name} are drawn.</span>
      {/if}
    </p>

    {#if name !== '' && !refusal && style}
      <ul class="mt-2 grid grid-cols-2 gap-3 sm:grid-cols-3" aria-busy={drawing}>
        {#each places as place (place)}
          {@const logo = here[place]}
          <li>
            <button
              type="button"
              onclick={() => choose(place)}
              aria-pressed={seed === first + place}
              class="ground choice rounded-box"
            >
              {#if logo}
                <LogoPicture {...logo} label={label(place)} stale={logo.stale} />
              {:else}
                <span class="sr-only">Logo {place + 1} of {LOGOS}, not drawn yet</span>
              {/if}
            </button>
          </li>
        {/each}
      </ul>
      <button type="button" onclick={sixMore} class="ui-button mt-4">Six more</button>
    {/if}

    {#if chosen}
      <section bind:this={large} aria-labelledby="chosen-heading" class="mt-10" data-testid="large">
        <h2 id="chosen-heading" class="ui-heading text-paper">Your logo</h2>
        <p class="mt-1 text-muted">{style?.name}, logo {seed - first + 1} of {LOGOS}</p>
        <div class={['large mt-3', chosen.stale && 'stale']}>
          <div class="ground rounded-box">
            <LogoPicture {...chosen} label="{name}, {style?.name}, on black" />
          </div>
          <div class="ground white rounded-box">
            <LogoPicture {...chosen} ink="black" label="{name}, {style?.name}, on white" />
          </div>
        </div>
      </section>
    {/if}
  {/if}

  <p class="mt-10 text-muted">
    No name yet? <a href={resolve('/generate')} class="ui-link">Generate one</a>.
  </p>
</main>

<style>
  /* Here and not as utilities: only the logo page loads this. A logo stands on its own black or
     white ground in every theme. */
  .ground {
    display: flex;
    align-items: center;
    justify-content: center;
    background: #000;
    color: #fff;
  }

  .white {
    background: #fff;
  }

  .choice {
    width: 100%;
    aspect-ratio: 3 / 2;
    padding: 0.75rem;
    cursor: pointer;
  }

  .choice[aria-pressed='true'] {
    /* Outside the black ground: the accent of a light theme is too dark to see on it. */
    box-shadow:
      0 0 0 2px var(--color-ink),
      0 0 0 6px var(--color-accent);
  }

  .style {
    display: flex;
    /* Two beside each other on the narrowest phones. */
    width: min(10rem, calc(50% - 0.25rem));
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
  }

  .sample {
    width: 100%;
    height: 5rem;
    padding: 0.25rem;
  }

  .slider {
    accent-color: var(--color-accent);
  }

  .state {
    min-height: 1.5rem;
  }

  .large {
    display: grid;
    gap: 0.75rem;
  }

  .large .ground {
    padding: 1rem;
  }

  /* A logo of one letter is far higher than wide. */
  .large .ground :global(img) {
    max-height: 28rem;
  }

  .stale {
    opacity: 0.5;
  }

  @media (min-width: 40rem) {
    .large .ground {
      padding: 2rem;
    }
  }

  @media (min-width: 64rem) {
    .large {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
