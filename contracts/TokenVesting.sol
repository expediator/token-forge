// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import "@openzeppelin/contracts/utils/ReentrancyGuard.sol";

/// @title TokenVesting — cliff + linear unlock vesting schedule
/// @notice Revocable by creator before cliff; non-revocable after cliff
contract TokenVesting is ReentrancyGuard {
    using SafeERC20 for IERC20;

    struct Schedule {
        address token;
        address beneficiary;
        address creator;
        uint256 totalAmount;
        uint256 claimedAmount;
        uint256 startTime;
        uint256 cliffSeconds;
        uint256 durationSeconds;
        bool    revocable;
        bool    revoked;
    }

    uint256 public scheduleCount;
    mapping(uint256 => Schedule) public schedules;
    mapping(address => uint256[]) public beneficiarySchedules;

    event ScheduleCreated(uint256 indexed id, address indexed beneficiary, uint256 amount);
    event TokensClaimed(uint256 indexed id, address indexed beneficiary, uint256 amount);
    event ScheduleRevoked(uint256 indexed id, uint256 returned);

    function createSchedule(
        address token,
        address beneficiary,
        uint256 amount,
        uint256 cliffSeconds,
        uint256 durationSeconds,
        bool revocable
    ) external returns (uint256 id) {
        require(durationSeconds > 0, "zero duration");
        require(cliffSeconds <= durationSeconds, "cliff > duration");
        require(amount > 0, "zero amount");
        require(beneficiary != address(0), "zero beneficiary");

        id = ++scheduleCount;
        schedules[id] = Schedule({
            token:            token,
            beneficiary:      beneficiary,
            creator:          msg.sender,
            totalAmount:      amount,
            claimedAmount:    0,
            startTime:        block.timestamp,
            cliffSeconds:     cliffSeconds,
            durationSeconds:  durationSeconds,
            revocable:        revocable,
            revoked:          false
        });
        beneficiarySchedules[beneficiary].push(id);

        IERC20(token).safeTransferFrom(msg.sender, address(this), amount);
        emit ScheduleCreated(id, beneficiary, amount);
    }

    function claimable(uint256 id) public view returns (uint256) {
        Schedule storage s = schedules[id];
        if (s.revoked || block.timestamp < s.startTime + s.cliffSeconds) return 0;
        uint256 elapsed = block.timestamp - s.startTime;
        uint256 vested = elapsed >= s.durationSeconds
            ? s.totalAmount
            : (s.totalAmount * elapsed) / s.durationSeconds;
        return vested > s.claimedAmount ? vested - s.claimedAmount : 0;
    }

    function claim(uint256 id) external nonReentrant {
        Schedule storage s = schedules[id];
        require(msg.sender == s.beneficiary, "not beneficiary");
        uint256 amount = claimable(id);
        require(amount > 0, "nothing to claim");
        s.claimedAmount += amount;
        IERC20(s.token).safeTransfer(s.beneficiary, amount);
        emit TokensClaimed(id, s.beneficiary, amount);
    }

    function revoke(uint256 id) external nonReentrant {
        Schedule storage s = schedules[id];
        require(msg.sender == s.creator, "not creator");
        require(s.revocable, "not revocable");
        require(!s.revoked, "already revoked");
        // Pay out what's vested so far
        uint256 vestedAmount = claimable(id);
        uint256 unvested = s.totalAmount - s.claimedAmount - vestedAmount;
        s.revoked = true;
        if (vestedAmount > 0) {
            s.claimedAmount += vestedAmount;
            IERC20(s.token).safeTransfer(s.beneficiary, vestedAmount);
        }
        if (unvested > 0) {
            IERC20(s.token).safeTransfer(s.creator, unvested);
        }
        emit ScheduleRevoked(id, unvested);
    }

    function getBeneficiarySchedules(address b) external view returns (uint256[] memory) {
        return beneficiarySchedules[b];
    }
}
