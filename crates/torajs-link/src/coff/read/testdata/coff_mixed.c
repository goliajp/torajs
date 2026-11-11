// The object of the COFF reader's fixture archive, `coff_mixed.lib`:
//
//   clang --target=x86_64-pc-windows-msvc -O1 -g -gcodeview \
//     -gno-codeview-command-line -fdebug-compilation-dir=. \
//     -ffile-prefix-map=$PWD=. \
//     -ffunction-sections -fdata-sections -c coff_mixed.c \
//     -o coff_mixed_fixture_object.obj
//   llvm-dlltool -m i386:x86-64 -d imported.def -l imported.lib
//   llvm-lib /out:coff_mixed.lib coff_mixed_fixture_object.obj imported.lib
#pragma section(".CRT$XCU", read)
#pragma section(".rdata$long_group_name", read)

__declspec(thread) int tls_counter = 7;
__declspec(selectany) int shared_any = 3;
int g_store;
extern int far_away;
extern void ext_fn(void);
__declspec(dllimport) void ImportedFn(void);
__declspec(dllimport) extern int ImportedData;
__attribute__((weak)) void maybe(void);

static void init_one(void) { tls_counter++; }
__declspec(allocate(".CRT$XCU")) void (*p_init)(void) = init_one;
__declspec(allocate(".rdata$long_group_name")) const char tag[] = "fixture";

int use(int x) {
    ext_fn();
    ImportedFn();
    if (maybe)
        maybe();
    g_store = 0x12345678;
    if (g_store == 5)
        x++;
    return tls_counter + shared_any + far_away + ImportedData + x + tag[x & 3];
}
