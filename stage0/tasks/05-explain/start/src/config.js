const DEFAULTS = { retries: 3, base: 100, factor: 2, cap: 800, retries429: 8 };

function withEnv(settings, env) {
  return env.RETRIES ? { ...settings, retries: Number(env.RETRIES) } : settings;
}

module.exports = { DEFAULTS, withEnv };
