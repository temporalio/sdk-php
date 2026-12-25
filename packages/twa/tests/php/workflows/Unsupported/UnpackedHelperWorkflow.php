<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedHelperWorkflow
{
    #[WorkflowMethod('UnpackedHelper')]
    public function run(array $parts)
    {
        return $this->join(...$parts);
    }

    private function join(string $first, string $second): string
    {
        return $first . $second;
    }
}
