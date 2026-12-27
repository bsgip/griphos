from griphos import Network, parse_ejson

def parse_ejson_file(fname: str) -> Network:
    """
    Parse an e-json file (with the given filename) into a Network.
    """
    with open(fname) as f:
        netw = parse_ejson(f)

    return netw
