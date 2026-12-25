<?php

declare(strict_types=1);

namespace App\Rules;

use App\Semantics\OpenActivityWorkflow;
use App\Semantics\PhpErrorWorkflow;
use App\Semantics\RunningHandlerWorkflow;
use App\TripBookingWorkflow;
use Temporal\Twa\World;

final class StandardChecksViolationsTest
{
    public function testPhpErrorRunCannotFinish(): void
    {
        World::of(PhpErrorWorkflow::class)->assertCanFinish();
    }

    public function testPhpErrorRunDoesNotFinish(): void
    {
        World::of(PhpErrorWorkflow::class)->assertFinishes();
    }

    public function testRunFinishesWithAnOpenActivity(): void
    {
        World::of(OpenActivityWorkflow::class)->assertNoOpenOperationAtTheEnd();
    }

    public function testRunStopsWithAPhpError(): void
    {
        World::of(PhpErrorWorkflow::class)->assertNoPhpError();
    }

    public function testRunFinishesWhileTheHandlerRuns(): void
    {
        World::of(RunningHandlerWorkflow::class)->withSignals('start', [])->assertHandlersFinishAtTheEnd();
    }

    public function testTripWithoutFailuresStartsNoCompensation(): void
    {
        World::of(TripBookingWorkflow::class)->withArguments('anna', 'Anna')->assertEachOperationStarts();
    }

    public function testRunningHandlerIsNotSound(): void
    {
        World::of(RunningHandlerWorkflow::class)->withSignals('start', [])->assertSound();
    }
}
