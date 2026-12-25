<?php

declare(strict_types=1);

namespace App\Rules;

use App\MoneyTransferWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class MoneyTransferRulesTest
{
    private static function world(): World
    {
        return World::of(MoneyTransferWorkflow::class)
            ->withArguments('small', 'A', 'B', 'ref', 10)
            ->withArguments('large', 'A', 'B', 'ref', 1000000)
            ->withFailures('withdraw', 'no funds')
            ->withFailures('deposit', 'closed')
            ->withLostAttempts(1);
    }

    public function testDepositFollowsTheWithdrawal(): void
    {
        self::world()->assertNever(Activity::of('deposit')->started()->logicalAnd(Activity::of('withdraw')->completed()->logicalNot()));
    }

    public function testTransferEnds(): void
    {
        self::world()->assertEventually(Run::finished());
    }

    public function testTransferCanFail(): void
    {
        self::world()->assertReachable(Run::status('failed'));
    }

    public function testFailedDepositKeepsTheMoney(): void
    {
        self::world()
            ->onlyArguments('small')
            ->withoutFailures('withdraw')
            ->withoutLostAttempts()
            ->assertWhen(Run::status('failed'), Activity::of('withdraw')->executed()->equals(1));
    }

    public function testNextStepClosesTheDeposit(): void
    {
        self::world()->onlyArguments('small')->withoutLostAttempts()->assertStep(Activity::of('deposit')->open(), Activity::of('deposit')->open()->logicalNot());
    }

    public function testFinishedTransferHasNoOpenDeposit(): void
    {
        self::world()->assertNever(Run::finished()->logicalAnd(Activity::of('deposit')->open()));
    }

    public function testCompletedDepositFollowsOneWithdrawal(): void
    {
        self::world()->assertWhen(Activity::of('deposit')->completed(), Activity::of('withdraw')->calls()->equals(1));
    }

    public function testDepositGetsTheSum(): void
    {
        self::world()->onlyArguments('small')->assertWhen(Activity::of('deposit')->started(), Activity::of('deposit')->calledWith('B', 'ref', 10));
    }

    public function testWithdrawalWithoutResultFailsTheTransfer(): void
    {
        self::world()->withNoResult('withdraw')->assertWhen(Run::finished(), Run::status('failed'));
    }

    public function testCaseWithoutResultsFailsTheTransfer(): void
    {
        self::world()->withoutResults('withdraw')->assertWhen(Run::finished(), Run::status('failed'));
    }

    public function testTransferIsSound(): void
    {
        self::world()->assertSound();
    }
}
