// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

import {Script} from "forge-std/Script.sol";
import {TipJar} from "../src/TipJar.sol";

contract TipJarScript is Script {
    TipJar public jar;

    function setUp() public {}

    function run() public {
        vm.startBroadcast();

        jar = new TipJar();

        vm.stopBroadcast();
    }
}
