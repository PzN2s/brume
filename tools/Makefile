CC ?= cc
PKG_CONFIG ?= $(shell command -v pkg-config 2>/dev/null || command -v pkgconf 2>/dev/null || printf pkg-config)
CFLAGS ?= -O2 -Wall -Wextra
PREFIX ?= $(HOME)/.local
BIN := brume-glyph

CPPFLAGS += $(shell $(PKG_CONFIG) --cflags pangocairo cairo)
LDLIBS += $(shell $(PKG_CONFIG) --libs pangocairo cairo)

all: $(BIN)

$(BIN): brume_glyph.c
	$(CC) $(CPPFLAGS) $(CFLAGS) -o $@ $< $(LDFLAGS) $(LDLIBS)

install: $(BIN)
	mkdir -p $(DESTDIR)$(PREFIX)/bin
	install -m 755 $(BIN) $(DESTDIR)$(PREFIX)/bin/$(BIN)

check: $(BIN)
	./$(BIN) --check

clean:
	rm -f $(BIN)

.PHONY: all install check clean
