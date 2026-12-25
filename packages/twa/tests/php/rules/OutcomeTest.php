<?php

declare(strict_types=1);

namespace App\Rules;

use App\Defects\UnknownTimeWorkflow;
use App\Semantics\OpenActivityWorkflow;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class OutcomeTest
{
    public function testKnownResult(): void
    {
        World::of(UnknownTimeWorkflow::class)->assertReachable(Run::result()->equals(1));
    }

    public function testCanFinishWithOpenActivity(): void
    {
        World::of(OpenActivityWorkflow::class)->assertCanFinish();
    }
}
