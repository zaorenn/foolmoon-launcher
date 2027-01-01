@rem Makes serce.exe (argument: where). MinGW's gcc: the code uses its vector types.
@gcc -O3 -std=gnu11 -mavx2 -mfma -mbmi2 -ffp-contract=fast -fno-trapping-math -fno-math-errno -D_GNU_SOURCE -I"%~dp0fft" -I"%~dp0." "%~dp0say.c" "%~dp0fft\fft.c" "%~dp0model.c" "%~dp0generator.c" "%~dp0language.c" "%~dp0text.c" "%~dp0engine.c" -lm -static -s -o "%~1"
