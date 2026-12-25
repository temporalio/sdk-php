<?php

declare(strict_types=1);

namespace App\Rules;

use App\Scopes\ReleasedAfterCancelWorkflow;
use App\Semantics\RunningHandlerWorkflow;
use Temporal\Twa\Message;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class StandardChecksTest
{
    public function testFinishedRunReceivedTheSignal(): void
    {
        World::of(RunningHandlerWorkflow::class)->withSignals('start', [])->assertWhen(Run::finished(), Message::of('start')->received()->equals(1));
    }

    public function testCancelledRunCompletes(): void
    {
        World::of(ReleasedAfterCancelWorkflow::class)
            ->withResults('Offer', 'accepted')
            ->withCancellation()
            ->assertReachable(Run::cancelRequested()->logicalAnd(Run::status('completed')));
    }
}
