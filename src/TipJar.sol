// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

contract TipJar {
    address public constant Owner = 0xfAe9208a66d1a226E8Bd4B400C908a2A418AA1a5;
    uint public tipTotal;
    address[] public Tippers;
    mapping(address => uint) public tips;

    function tip() public payable {
        require(msg.value > 0, "Tip value must be greater than 0");
        if (tips[msg.sender] == 0) {
            Tippers.push(msg.sender);
        }
        tips[msg.sender] += msg.value;
        tipTotal += msg.value;
    }

    function withdrawl() public {
        require(msg.sender == Owner, "Only owner can withdrawl!");
        payable(Owner).transfer(address(this).balance);
    }

    function viewTippers() public view returns (address[] memory) {
        return Tippers;
    }

    function viewBalance() public view returns (uint) {
        return address(this).balance;
    }
}
