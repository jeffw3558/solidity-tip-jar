// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

import {Test} from "forge-std/Test.sol";
import {TipJar} from "../src/TipJar.sol";

contract TipJarTest is Test {
    TipJar public jar;
    address public owner;
    address public alice = makeAddr("alice");
    address public bob = makeAddr("bob");

    function setUp() public {
        jar = new TipJar();
        owner = jar.Owner();
        vm.deal(alice, 10 ether);
        vm.deal(bob, 10 ether);
    }

    function test_OwnerIsHardCodedAddress() public view {
        assertEq(owner, 0xfAe9208a66d1a226E8Bd4B400C908a2A418AA1a5);
    }

    function test_StartsEmpty() public view {
        assertEq(jar.tipTotal(), 0);
        assertEq(jar.viewBalance(), 0);
        assertEq(jar.viewTippers().length, 0);
    }

    function test_TipRecordsTipperAndAmount() public {
        vm.prank(alice);
        jar.tip{value: 1 ether}();

        assertEq(jar.tips(alice), 1 ether);
        assertEq(jar.tipTotal(), 1 ether);
        assertEq(jar.viewBalance(), 1 ether);
        assertEq(address(jar).balance, 1 ether);

        address[] memory tippers = jar.viewTippers();
        assertEq(tippers.length, 1);
        assertEq(tippers[0], alice);
        assertEq(jar.Tippers(0), alice);
    }

    function test_RevertWhen_TipIsZero() public {
        vm.prank(alice);
        vm.expectRevert("Tip value must be greater than 0");
        jar.tip{value: 0}();
    }

    function test_RepeatTipperIsListedOnce() public {
        vm.startPrank(alice);
        jar.tip{value: 1 ether}();
        jar.tip{value: 2 ether}();
        vm.stopPrank();

        assertEq(jar.tips(alice), 3 ether);
        assertEq(jar.tipTotal(), 3 ether);
        assertEq(jar.viewTippers().length, 1);
    }

    function test_MultipleTippersInOrder() public {
        vm.prank(alice);
        jar.tip{value: 1 ether}();
        vm.prank(bob);
        jar.tip{value: 0.5 ether}();

        address[] memory tippers = jar.viewTippers();
        assertEq(tippers.length, 2);
        assertEq(tippers[0], alice);
        assertEq(tippers[1], bob);
        assertEq(jar.tips(alice), 1 ether);
        assertEq(jar.tips(bob), 0.5 ether);
        assertEq(jar.tipTotal(), 1.5 ether);
    }

    function test_OwnerCanWithdrawl() public {
        vm.prank(alice);
        jar.tip{value: 1 ether}();
        vm.prank(bob);
        jar.tip{value: 2 ether}();

        uint ownerBalanceBefore = owner.balance;

        vm.prank(owner);
        jar.withdrawl();

        assertEq(owner.balance, ownerBalanceBefore + 3 ether);
        assertEq(jar.viewBalance(), 0);
        // The running totals are a history of tips, so they stay after a withdrawl.
        assertEq(jar.tipTotal(), 3 ether);
        assertEq(jar.tips(alice), 1 ether);
    }

    function test_RevertWhen_NonOwnerWithdrawls() public {
        vm.prank(alice);
        jar.tip{value: 1 ether}();

        vm.prank(alice);
        vm.expectRevert("Only owner can withdrawl!");
        jar.withdrawl();

        assertEq(jar.viewBalance(), 1 ether);
    }

    function test_WithdrawlWithEmptyJar() public {
        uint ownerBalanceBefore = owner.balance;

        vm.prank(owner);
        jar.withdrawl();

        assertEq(owner.balance, ownerBalanceBefore);
    }

    function test_RevertWhen_PlainEthSent() public {
        // There is no receive() function, so ETH must come in through tip().
        vm.prank(alice);
        (bool ok,) = address(jar).call{value: 1 ether}("");
        assertFalse(ok);
        assertEq(jar.viewBalance(), 0);
    }

    function testFuzz_Tip(uint96 amount) public {
        vm.assume(amount > 0);
        vm.deal(alice, amount);

        vm.prank(alice);
        jar.tip{value: amount}();

        assertEq(jar.tips(alice), amount);
        assertEq(jar.tipTotal(), amount);
        assertEq(jar.viewBalance(), amount);
    }
}
