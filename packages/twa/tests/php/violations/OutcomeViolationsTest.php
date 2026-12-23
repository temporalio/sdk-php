<?php

declare(strict_types=1);

namespace App\Rules;

use App\Defects\BoundedLoopWorkflow;
use App\Defects\UnknownTimeWorkflow;
use App\Refused\UnpackingWorkflow;
use App\Semantics\EqualExceptionsWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class OutcomeViolationsTest
{
    public function testUnknownTime(): void
    {
        World::of(UnknownTimeWorkflow::class)->assertAlways(Run::property('time')->equals(0));
    }

    public function testBoundStopsTheRule(): void
    {
        World::of(BoundedLoopWorkflow::class)->withMaxOperations(1)->assertNever(Run::status('failed'));
    }

    public function testBoundStopsTheStandardCheck(): void
    {
        World::of(BoundedLoopWorkflow::class)->withMaxOperations(1)->assertFinishes();
    }

    public function testBoundHidesTheDeposit(): void
    {
        World::of(BoundedLoopWorkflow::class)->withMaxOperations(1)->assertEachOperationStarts();
    }

    public function testStandardCheckError(): void
    {
        World::of(EqualExceptionsWorkflow::class)->assertNoPhpError();
    }

    public function testBoundStopsTheRun(): void
    {
        World::of(UnpackingWorkflow::class)->withMaxOperations(1)->assertFinishes();
    }

    public function testNoFailedRun(): void
    {
        World::of(UnpackingWorkflow::class)->assertWhen(Run::status('failed'), Run::finished());
    }

    public function testBoundStopsSoundness(): void
    {
        World::of(BoundedLoopWorkflow::class)->withMaxOperations(1)->assertSound();
    }

    public function testSoundnessError(): void
    {
        World::of(EqualExceptionsWorkflow::class)->assertSound();
    }
}
