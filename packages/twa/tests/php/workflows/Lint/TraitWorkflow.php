<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitWorkflow
{
    use Clock;

    #[WorkflowMethod]
    public function run()
    {
        return $this->stamp();
    }
}
