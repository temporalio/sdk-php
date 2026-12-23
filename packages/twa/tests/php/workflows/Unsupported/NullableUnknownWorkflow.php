<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullableUnknownWorkflow
{
    #[WorkflowMethod]
    public function run(?\DateTimeInterface $x)
    {
        return $this->size($x);
    }

    private function size(\DateTimeInterface $value): string
    {
        return 'a';
    }
}
