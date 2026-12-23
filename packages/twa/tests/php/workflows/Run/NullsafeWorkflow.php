<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullsafeWorkflow
{
    private ?NullsafeBox $box = null;

    #[WorkflowMethod('Nullsafe')]
    public function run()
    {
        $first = $this->box?->label();
        $this->box = new NullsafeBox();
        $second = $this->box?->label();

        return ($first ?? 'none') . '-' . $second;
    }
}
