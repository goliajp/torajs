// destructuring the process object reads its members
const { env, stdout, argv } = process;
console.log(typeof env, typeof stdout, argv.length === process.argv.length);
console.log(env.HOME === process.env.HOME);
stdout.write("stdout through a destructured stream\n");
