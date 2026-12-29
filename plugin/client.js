window.__ModuleLoader__.load({
  id: 'local.skillzentrale.dsh',
  factory() {
    const dictionaries = {
      en: {
        'create.label': 'Skillzentrale: create skill',
        'create.description': 'Refresh the latest upstream skills and create a guided skill-creation Session',
        'cached.label': 'Skillzentrale: create skill using cached upstream',
        'cached.description': 'Explicitly reuse the last verified cached skills when GitHub is unavailable',
        'notice.requestFailed': 'Skillzentrale could not reach its local Host action. No prompt was sent.',
      },
      zh: {
        'create.label': 'Skillzentrale：创建技能',
        'create.description': '刷新上游最新技能，并创建引导式技能创建会话',
        'cached.label': 'Skillzentrale：使用缓存创建技能',
        'cached.description': 'GitHub 不可用时，明确复用上次校验通过的缓存技能',
        'notice.requestFailed': 'Skillzentrale 无法连接本地 Host 操作。未发送任何提示词。',
      },
    };
    return {
      inject: ['locale'],
      apply(ctx) {
        const locale = ctx.locale ?? ctx.get?.('locale');
        if (!locale || typeof locale.register !== 'function' || typeof locale.bind !== 'function') return;
        ctx.effect?.(() => locale.register('skillzentrale', dictionaries), 'skillzentrale: dictionaries');
        const t = locale.bind('skillzentrale');
        const commandUi = ctx.get?.('commandUi');
        if (!commandUi?.register) return;

        async function invoke(session, allowCached) {
          const localeId = locale.getLocale?.()?.active ?? 'en';
          try {
            const response = await globalThis.fetch('/skillzentrale/create', {
              method: 'POST',
              credentials: 'same-origin',
              headers: { 'content-type': 'application/json', 'x-skillzentrale-action': 'create' },
              body: JSON.stringify({ sessionId: session.sessionId, locale: localeId, allowCached }),
            });
            const payload = await response.json().catch(() => null);
            const text = payload?.result?.text;
            if (!response.ok || typeof text !== 'string' || !text.trim()) throw new Error(`HTTP ${response.status}`);
            session.input?.notify?.('info', text);
          } catch {
            session.input?.notify?.('error', t('notice.requestFailed'));
          }
        }

        ctx.effect?.(() => commandUi.register({
          name: 'skillzentrale-create',
          label: () => t('create.label'),
          description: () => t('create.description'),
          available: (session) => typeof session?.sessionId === 'string',
          ui: { kind: 'action', run(session) { return invoke(session, false); } },
        }), 'skillzentrale: localized create command');

        ctx.effect?.(() => commandUi.register({
          name: 'skillzentrale-create-cached',
          label: () => t('cached.label'),
          description: () => t('cached.description'),
          available: (session) => typeof session?.sessionId === 'string',
          ui: { kind: 'action', run(session) { return invoke(session, true); } },
        }), 'skillzentrale: localized cached create command');
      },
    };
  },
});
