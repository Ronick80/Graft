<script lang="ts">
  import { AlertCircle, ArrowUp, Cloud, Loader2, X } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let selectedRemote = $state('');
  let localBranch = $state('');
  let remoteBranch = $state('');
  let remoteBranchEdited = $state(false);
  let setUpstream = $state(true);
  let forceWithLease = $state(false);
  let pushTags = $state(false);

  const busy = $derived(tab.busyMessage !== null);
  const hasRemotes = $derived(tab.remotes.length > 0);
  const hasCommits = $derived(!!tab.info.headHash);
  const localBranches = $derived(tab.refs?.localBranches ?? []);

  const currentBranchMeta = $derived(
    localBranches.find((b) => b.shortName === localBranch) ?? null,
  );
  const isFirstTimePush = $derived(!currentBranchMeta?.upstream);

  const refspec = $derived.by(() => {
    const loc = localBranch.trim();
    const rem = remoteBranch.trim();
    if (!loc) return '';
    return rem && rem !== loc ? `${loc}:${rem}` : loc;
  });

  const commandPreview = $derived.by(() => {
    const parts = ['git', 'push'];
    if (setUpstream) parts.push('-u');
    if (forceWithLease) parts.push('--force-with-lease');
    if (pushTags) parts.push('--tags');
    if (selectedRemote) parts.push(selectedRemote);
    if (refspec) parts.push(refspec);
    return parts.join(' ');
  });

  const canPush = $derived(
    !busy && hasRemotes && hasCommits && !!selectedRemote.trim() && !!localBranch.trim(),
  );

  // Initialize form whenever Push modal opens or remotes list updates while open
  $effect(() => {
    if (!graftStore.pushModalOpen) return;

    const preferredRemote =
      tab.remotes.find((r) => r.name === 'origin')?.name ?? tab.remotes[0]?.name ?? '';
    if (!selectedRemote || !tab.remotes.some((r) => r.name === selectedRemote)) {
      selectedRemote = preferredRemote;
    }

    const headBr = tab.info.headRef ?? localBranches[0]?.shortName ?? '';
    localBranch = headBr;
    remoteBranchEdited = false;

    const meta = localBranches.find((b) => b.shortName === headBr);
    if (meta?.upstream) {
      const slash = meta.upstream.indexOf('/');
      if (slash > 0) {
        const upRemote = meta.upstream.slice(0, slash);
        const upBranch = meta.upstream.slice(slash + 1);
        if (tab.remotes.some((r) => r.name === upRemote)) {
          selectedRemote = upRemote;
        }
        remoteBranch = upBranch;
      } else {
        remoteBranch = headBr;
      }
      setUpstream = false;
    } else {
      remoteBranch = headBr;
      setUpstream = true;
    }

    forceWithLease = false;
    pushTags = false;
  });

  function onLocalBranchChange(nextBranch: string) {
    localBranch = nextBranch;
    const meta = localBranches.find((b) => b.shortName === nextBranch);
    if (!remoteBranchEdited) {
      if (meta?.upstream) {
        const slash = meta.upstream.indexOf('/');
        remoteBranch = slash > 0 ? meta.upstream.slice(slash + 1) : nextBranch;
        setUpstream = false;
      } else {
        remoteBranch = nextBranch;
        setUpstream = true;
      }
    }
  }

  async function submitPush() {
    if (!canPush) return;
    const ok = await graftStore.push(tab, {
      remote: selectedRemote.trim(),
      branch: refspec,
      setUpstream,
      forceWithLease,
      pushTags,
    });
    if (ok) {
      graftStore.pushModalOpen = false;
    }
  }
</script>

{#if graftStore.pushModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.55);"
    onclick={() => !busy && (graftStore.pushModalOpen = false)}
  >
    <div
      class="w-[540px] max-w-[94vw] overflow-hidden rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div
        class="flex items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <ArrowUp size={16} style="color: var(--success);" />
          <span>Push to Remote</span>
        </div>
        <button
          disabled={busy}
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.pushModalOpen = false)}
        >
          <X size={15} />
        </button>
      </div>

      <form
        class="space-y-3.5 p-4 text-xs"
        onsubmit={(e) => {
          e.preventDefault();
          submitPush();
        }}
      >
        <!-- Missing Remote Guidance -->
        {#if !hasRemotes}
          <div
            class="flex items-start justify-between gap-3 rounded-md border p-3"
            style="background: rgba(251, 191, 36, 0.12); border-color: var(--warning);"
          >
            <div class="flex items-start gap-2">
              <AlertCircle size={15} style="color: var(--warning);" class="mt-0.5 shrink-0" />
              <div>
                <div class="font-semibold" style="color: var(--text-primary);">
                  No remote repository configured
                </div>
                <p class="mt-0.5 text-[0.72rem]" style="color: var(--text-secondary);">
                  Add a remote (such as <code class="font-mono">origin</code>) before pushing.
                </p>
              </div>
            </div>
            <button
              type="button"
              class="flex shrink-0 items-center gap-1 rounded px-2.5 py-1 text-[0.72rem] font-semibold"
              style="background: var(--accent); color: var(--accent-contrast);"
              onclick={() => (graftStore.remotesModalOpen = true)}
            >
              <Cloud size={12} />
              <span>Add Remote…</span>
            </button>
          </div>
        {:else if !hasCommits}
          <div
            class="flex items-center gap-2 rounded-md border p-3"
            style="background: rgba(251, 191, 36, 0.12); border-color: var(--warning); color: var(--text-primary);"
          >
            <AlertCircle size={15} style="color: var(--warning);" class="shrink-0" />
            <span>This repository has no commits yet. Create an initial commit before pushing.</span>
          </div>
        {:else if isFirstTimePush}
          <div
            class="rounded-md border px-3 py-2 text-[0.72rem]"
            style="background: var(--bg-selection); border-color: var(--accent); color: var(--text-primary);"
          >
            Branch <strong class="font-mono">{localBranch}</strong> is not tracking a remote branch
            yet. Pushing with <strong>Set upstream tracking</strong> enabled will link
            <code class="font-mono">{localBranch} → {selectedRemote}/{remoteBranch || localBranch}</code>
            for future one-click Pull &amp; Push.
          </div>
        {/if}

        <!-- Remote Selector -->
        <div>
          <div class="mb-1 flex items-center justify-between">
            <label for="push-remote" style="color: var(--text-secondary);">Destination Remote</label>
            <button
              type="button"
              class="text-[0.72rem] hover:underline"
              style="color: var(--accent);"
              onclick={() => (graftStore.remotesModalOpen = true)}
            >
              Manage Remotes…
            </button>
          </div>
          <select
            id="push-remote"
            bind:value={selectedRemote}
            disabled={!hasRemotes}
            class="w-full rounded px-2.5 py-1.5 outline-none disabled:opacity-50"
            style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
          >
            {#if !hasRemotes}
              <option value="">(no remotes configured)</option>
            {:else}
              {#each tab.remotes as r (r.name)}
                <option value={r.name}>{r.name} — {r.pushUrl || r.fetchUrl}</option>
              {/each}
            {/if}
          </select>
        </div>

        <!-- Local -> Remote Branch Mapping -->
        <div class="grid grid-cols-2 gap-3">
          <div>
            <label for="push-local-br" class="mb-1 block" style="color: var(--text-secondary);">
              Branch to Push
            </label>
            <select
              id="push-local-br"
              value={localBranch}
              disabled={localBranches.length === 0}
              onchange={(e) => onLocalBranchChange((e.currentTarget as HTMLSelectElement).value)}
              class="w-full rounded px-2.5 py-1.5 outline-none disabled:opacity-50"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            >
              {#if localBranches.length === 0}
                <option value="">(no local branches)</option>
              {:else}
                {#each localBranches as b (b.fullName)}
                  <option value={b.shortName}>
                    {b.shortName}{b.isHead ? ' (HEAD)' : ''}
                  </option>
                {/each}
              {/if}
            </select>
          </div>

          <div>
            <label for="push-remote-br" class="mb-1 block" style="color: var(--text-secondary);">
              Remote Branch Name
            </label>
            <input
              id="push-remote-br"
              value={remoteBranch}
              oninput={(e) => {
                remoteBranch = (e.currentTarget as HTMLInputElement).value;
                remoteBranchEdited = true;
              }}
              placeholder={localBranch || 'main'}
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>
        </div>

        <!-- Options -->
        <div class="space-y-2 pt-1">
          <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-primary);">
            <input type="checkbox" bind:checked={setUpstream} />
            <span>
              Set upstream / remote tracking (<code class="font-mono">-u</code>)
            </span>
          </label>

          <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
            <input type="checkbox" bind:checked={pushTags} />
            <span>Push all tags (<code class="font-mono">--tags</code>)</span>
          </label>

          <label class="flex cursor-pointer items-center gap-2" style="color: var(--warning);">
            <input type="checkbox" bind:checked={forceWithLease} />
            <span>Force push safely (<code class="font-mono">--force-with-lease</code>)</span>
          </label>
        </div>

        <!-- Exact Command Preview -->
        <div
          class="selectable rounded border px-2.5 py-1.5 font-mono text-[0.72rem]"
          style="background: var(--bg-canvas); border-color: var(--border-subtle); color: var(--text-muted);"
        >
          {commandPreview}
        </div>

        <!-- Footer Buttons -->
        <div class="flex justify-end gap-2 pt-1">
          <button
            type="button"
            disabled={busy}
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={() => (graftStore.pushModalOpen = false)}
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!canPush}
            class="flex items-center gap-1.5 rounded px-4 py-1.5 font-semibold disabled:opacity-45"
            style="background: var(--success); color: var(--accent-contrast);"
          >
            {#if busy}
              <Loader2 size={13} class="animate-spin" />
              <span>Pushing…</span>
            {:else}
              <ArrowUp size={13} />
              <span>Push</span>
            {/if}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
