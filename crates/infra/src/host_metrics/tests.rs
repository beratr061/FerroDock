use super::*;

const SURVEY: &str = "cpu  100 10 50 800 40 0 5 5 30 0\ncpu0 50 5 25 400 20 0 2 3 15 0\n\
    intr 12 0 1\nMemTotal:        8000000 kB\nMemFree:          100000 kB\n\
    MemAvailable:    6000000 kB\n\
    Inter-|   Receive                |  Transmit\n\
    \x20face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets\n\
    \x20   lo: 999 1 0 0 0 0 0 0 999 1 0 0 0 0 0 0\n\
    \x20 eth0: 5000 1 0 0 0 0 0 0 700 1 0 0 0 0 0 0\n\
    enp3s0:10 1 0 0 0 0 0 0 20 1 0 0 0 0 0 0\n\
    eth0.100: 4000 1 0 0 0 0 0 0 600 1 0 0 0 0 0 0\n\
    vethab12: 777 1 0 0 0 0 0 0 777 1 0 0 0 0 0 0\n\
    br-1234: 777 1 0 0 0 0 0 0 777 1 0 0 0 0 0 0\n\
    Filesystem     1024-blocks     Used Available Capacity Mounted on\n\
    /dev/sda1         20000000 12000000   6000000      67% /\n";

#[test]
fn a_survey_becomes_a_snapshot() {
    let read = snapshot(SURVEY, listed_disk(SURVEY));
    let expected = HostSnapshot {
        processor_busy: 170,
        processor_total: 1010,
        memory: Space {
            used: 2_000_000 * 1024,
            total: 8_000_000 * 1024,
        },
        disk: Space {
            used: 12_000_000 * 1024,
            total: 18_000_000 * 1024,
        },
        traffic: Some(Traffic {
            received: 5010,
            sent: 720,
        }),
    };
    assert_eq!(read, Some(expected));
}

#[test]
fn missing_parts_are_not_invented() {
    let without_network: String = SURVEY
        .lines()
        .filter(|line| !line.contains("eth") && !line.contains("enp"))
        .fold(String::new(), |text, line| text + line + "\n");
    let read = snapshot(&without_network, listed_disk(&without_network));
    assert_eq!(read.map(|read| read.traffic), Some(None));
    assert_eq!(snapshot("", None), None);
    assert_eq!(snapshot("cpu  1 2 3\n", listed_disk(SURVEY)), None);
}

#[tokio::test]
async fn interface_counters_are_read_from_sysfs() -> std::io::Result<()> {
    let root = std::env::temp_dir().join(format!("fd-net-{}", std::process::id()));
    for (name, received, sent) in [("eth0", 5000, 700), ("docker0", 9, 9)] {
        let statistics = root.join(name).join("statistics");
        std::fs::create_dir_all(&statistics)?;
        std::fs::write(statistics.join("rx_bytes"), format!("{received}\n"))?;
        std::fs::write(statistics.join("tx_bytes"), format!("{sent}\n"))?;
    }
    let survey = listed_interfaces(&root).await.unwrap_or_default();
    let missing = listed_interfaces(&root.join("missing")).await;
    std::fs::remove_dir_all(&root)?;
    let expected = Traffic {
        received: 5000,
        sent: 700,
    };
    assert_eq!(traffic(&survey), Some(expected));
    assert_eq!(missing, None);
    Ok(())
}
