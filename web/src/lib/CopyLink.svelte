<!--
  Copies the result's shareable URL (SPEC §6.1) with the Clipboard API. Where that isn't
  available (an insecure origin, a refused permission), it shows the URL to copy by hand.
-->
<script lang="ts">
  let {
    url,
    clipboard = typeof navigator === 'undefined' ? undefined : navigator.clipboard,
  }: {
    url: string;
    clipboard?: Pick<Clipboard, 'writeText'>;
  } = $props();

  let status = $state<'idle' | 'copied' | 'failed'>('idle');

  async function copy() {
    try {
      if (!clipboard) throw new Error('no clipboard');
      await clipboard.writeText(url);
      status = 'copied';
    } catch {
      status = 'failed';
    }
  }
</script>

<div class="flex flex-col gap-2">
  <button type="button" onclick={copy} class="ui-button self-start"> Copy link </button>
  <p role="status" class="text-sm text-muted">
    {#if status === 'copied'}
      Link copied. Send it to your bandmates.
    {:else if status === 'failed'}
      Couldn't copy the link. Copy it from here:
    {/if}
  </p>
  {#if status === 'failed'}
    <label class="sr-only" for="share-url">Link to this result</label>
    <input
      id="share-url"
      type="text"
      readonly
      value={url}
      onfocus={(event) => event.currentTarget.select()}
      class="ui-field w-full px-3 py-2 text-sm"
    />
  {/if}
</div>
