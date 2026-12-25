<?php

declare(strict_types=1);

namespace App\Rules;

use App\MediaRevisionWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class MediaRevisionRulesTest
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

    public function testReleaseFollowsTheValidation(): void
    {
        self::world()->assertNever(Activity::of('release')->started()->logicalAnd(Activity::of('validate')->completed()->logicalNot()));
    }

    public function testRevisionEnds(): void
    {
        self::world()->assertEventually(Run::finished());
    }

    public function testRevisionCanFail(): void
    {
        self::world()->assertReachable(Run::status('failed'));
    }

    public function testFailedReleaseKeepsTheMedia(): void
    {
        self::world()
            ->onlyArguments('small')
            ->withoutFailures('validate')
            ->withoutLostAttempts()
            ->assertWhen(Run::status('failed'), Activity::of('validate')->executed()->equals(1));
    }

    public function testNextStepClosesTheRelease(): void
    {
        self::world()->onlyArguments('small')->withoutLostAttempts()->assertStep(Activity::of('release')->open(), Activity::of('release')->open()->logicalNot());
    }

    public function testFinishedRevisionHasNoOpenRelease(): void
    {
        self::world()->assertNever(Run::finished()->logicalAnd(Activity::of('release')->open()));
    }

    public function testCompletedReleaseFollowsOneValidation(): void
    {
        self::world()->assertWhen(Activity::of('release')->completed(), Activity::of('validate')->calls()->equals(1));
    }

    public function testReleaseGetsTheSum(): void
    {
        self::world()->onlyArguments('small')->assertWhen(Activity::of('release')->started(), Activity::of('release')->calledWith('B', 'ref', 10));
    }

    public function testValidationWithoutResultFailsTheRevision(): void
    {
        self::world()->withNoResult('validate')->assertWhen(Run::finished(), Run::status('failed'));
    }

    public function testCaseWithoutResultsFailsTheRevision(): void
    {
        self::world()->withoutResults('validate')->assertWhen(Run::finished(), Run::status('failed'));
    }

    public function testRevisionIsSound(): void
    {
        self::world()->assertSound();
    }
}
