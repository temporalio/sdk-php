<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitAlias
{
    use LiveClock { now as clock; }

    #[WorkflowMethod]
    public function run()
    {
        return $this->clock();
    }
}
