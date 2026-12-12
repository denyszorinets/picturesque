<script lang="ts">
  /** A name field that saves on Enter or when left, and cancels on Escape. */
  interface Props {
    value: string | null;
    label: string;
    placeholder?: string;
    disabled?: boolean;
    testid?: string;
    /** Focus the field when shown. */
    autofocus?: boolean;
    onsave: (name: string) => void;
    oncancel?: () => void;
  }

  let {
    value,
    label,
    placeholder,
    disabled = false,
    testid,
    autofocus = false,
    onsave,
    oncancel,
  }: Props = $props();

  let input = $state<HTMLInputElement>();
  // Follows the saved name until the user edits it.
  let text = $derived(value ?? "");
  $effect(() => {
    if (autofocus) input?.focus();
  });

  function save() {
    if (text.trim() !== (value ?? "")) onsave(text);
    else oncancel?.();
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      input?.blur();
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      text = value ?? "";
      oncancel?.();
      input?.blur();
    }
  }
</script>

<input
  bind:this={input}
  bind:value={text}
  class="name"
  type="text"
  maxlength="100"
  aria-label={label}
  {placeholder}
  {disabled}
  data-testid={testid}
  onkeydown={keydown}
  onblur={save}
/>

<style>
  .name {
    min-width: 0;
    width: 100%;
    font: inherit;
  }
</style>
