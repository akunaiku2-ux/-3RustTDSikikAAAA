#include <libtorrent/load_torrent.hpp>
#include <libtorrent/torrent_info.hpp>

// Same synthetic bencoded fixture as the librqbit probe. No swarm is started.
constexpr char metadata[] = "d4:infod6:lengthi1e4:name11:fixture.bin"
                            "12:piece lengthi16384e6:pieces20:01234567890123456789ee";

int main() {
    const libtorrent::load_torrent_limits limits{};
    libtorrent::error_code error;
    const auto parsed = libtorrent::load_torrent_buffer({metadata, sizeof(metadata) - 1}, error, limits);
    if (error || !parsed.ti || parsed.ti->num_files() != 1 || parsed.ti->total_size() != 1) {
        return 1;
    }
    return 0;
}
