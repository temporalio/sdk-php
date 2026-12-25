<?php

declare(strict_types=1);

namespace App\Rules;

use App\MediaBatchWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Value;
use Temporal\Twa\World;

final class MediaBatchRulesTest
{
    public function testReleaseGetsTheBalance(): void
    {
        World::of(MediaBatchWorkflow::class)
            ->withArguments('one', 'bank', 1)
            ->withSignals('validate', ['A', 'ref-1', 10])
            ->assertWhen(Activity::of('release')->started(), Activity::of('release')->calledWith('bank', Value::any(), 10));
    }
}
