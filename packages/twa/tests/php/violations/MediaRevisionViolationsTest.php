<?php

declare(strict_types=1);

namespace App\Rules;

use App\MediaRevisionWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class MediaRevisionViolationsTest
{
    private static function world(): World
    {
        return World::of(MediaRevisionWorkflow::class)
            ->withArguments('small', 'A', 'B', 'ref', 10)
            ->withArguments('large', 'A', 'B', 'ref', 1000000)
            ->withFailures('validate', 'no media')
            ->withFailures('release', 'closed')
            ->withLostAttempts(1);
    }

    public function testFailedReleaseLosesMedia(): void
    {
        self::world()->assertWhen(Run::finished(), Activity::of('validate')->executed()->equals(Activity::of('release')->executed()));
    }

    public function testLostAttemptValidatesTwice(): void
    {
        self::world()
            ->onlyArguments('small')
            ->withoutFailures('validate')
            ->assertWhen(Run::status('failed'), Activity::of('validate')->executed()->equals(1));
    }

    public function testRevisionFailsOnlyAfterTheReleaseStarts(): void
    {
        self::world()->assertPrecedes(Activity::of('release')->started(), Run::status('failed'));
    }

    public function testConditionThatNeverHolds(): void
    {
        self::world()->withoutFailures()->assertWhen(Run::status('failed'), Activity::of('release')->executed()->equals(0));
    }

    public function testRunningRevisionCanFailInOneStep(): void
    {
        self::world()->onlyArguments('small')->assertNoStep(Run::status('running'), Run::status('failed'));
    }

    public function testBoundHidesTheCompletion(): void
    {
        self::world()->withoutFailures()->withoutLostAttempts()->atMostOperations(1)->assertEventually(Run::status('completed'));
    }

    public function testFailedRevisionDoesNotComplete(): void
    {
        self::world()->onlyArguments('small')->withoutLostAttempts()->withoutFailures('validate')->assertEventually(Run::status('completed'));
    }

    public function testValidationWithoutResultStartsNoRelease(): void
    {
        self::world()->withoutResults('validate')->assertEachOperationStarts();
    }

    public function testCaseThatAddsAFailure(): void
    {
        self::world()->onlyFailures('release', 'busy')->assertEventually(Run::finished());
    }

    public function testStandardCaseThatAddsAFailure(): void
    {
        self::world()->onlyFailures('release', 'busy')->assertSound();
    }

    public function testUnknownActivity(): void
    {
        self::world()->assertAlways(Activity::of('validated')->executed()->lessThan(2));
    }
}
