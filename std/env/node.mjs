const denied = () => JSON.stringify({tag:"Err", values:[{tag:"Failure", values:["Environment access denied"]}]});

// The host chooses every readable name. Never enumerate or return the whole environment.
export function createEnvStorage(factory, names, env = process.env) {
  if (!Array.isArray(names)) throw new TypeError("Expected an array of environment names");
  const snapshot = new Map();
  for (const name of names) {
    if (typeof name !== "string" || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) {
      throw new TypeError("Invalid environment name");
    }
    const value = Object.hasOwn(env, name) ? env[name] : undefined;
    if (value !== undefined && typeof value !== "string") throw new TypeError("Expected environment text");
    snapshot.set(name, value);
  }
  return factory({
    get(key) {
      if (!snapshot.has(key)) return denied();
      const value = snapshot.get(key);
      return JSON.stringify({tag:"Ok", values:[value === undefined ? {tag:"None"} : {tag:"Some", value}]});
    },
    set: denied,
    remove: denied,
  });
}
