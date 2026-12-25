<?php

declare(strict_types=1);

namespace App\Rules;

use App\MoneyTransferWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class MoneyTransferViolationsTest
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

    public function testFailedDepositLosesMoney(): void
    {
        self::world()->assertWhen(Run::finished(), Activity::of('withdraw')->executed()->equals(Activity::of('deposit')->executed()));
    }

    public function testLostAttemptWithdrawsTwice(): void
    {
        self::world()
            ->onlyArguments('small')
            ->withoutFailures('withdraw')
            ->assertWhen(Run::status('failed'), Activity::of('withdraw')->executed()->equals(1));
    }

    public function testTransferFailsOnlyAfterTheDepositStarts(): void
    {
        self::world()->assertPrecedes(Activity::of('deposit')->started(), Run::status('failed'));
    }

    public function testConditionThatNeverHolds(): void
    {
        self::world()->withoutFailures()->assertWhen(Run::status('failed'), Activity::of('deposit')->executed()->equals(0));
    }

    public function testRunningTransferCanFailInOneStep(): void
    {
        self::world()->onlyArguments('small')->assertNoStep(Run::status('running'), Run::status('failed'));
    }

    public function testBoundHidesTheCompletion(): void
    {
        self::world()->withoutFailures()->withoutLostAttempts()->atMostOperations(1)->assertEventually(Run::status('completed'));
    }

    public function testFailedTransferDoesNotComplete(): void
    {
        self::world()->onlyArguments('small')->withoutLostAttempts()->withoutFailures('withdraw')->assertEventually(Run::status('completed'));
    }

    public function testWithdrawalWithoutResultStartsNoDeposit(): void
    {
        self::world()->withoutResults('withdraw')->assertEachOperationStarts();
    }

    public function testCaseThatAddsAFailure(): void
    {
        self::world()->onlyFailures('deposit', 'busy')->assertEventually(Run::finished());
    }

    public function testStandardCaseThatAddsAFailure(): void
    {
        self::world()->onlyFailures('deposit', 'busy')->assertSound();
    }

    public function testUnknownActivity(): void
    {
        self::world()->assertAlways(Activity::of('withdrawal')->executed()->lessThan(2));
    }
}
