<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EntryDefaultConstantWorkflow
{
    private const BASE = 10;

    #[WorkflowMethod]
    public function run(?int $value = null, int $limit = self::BASE + 1)
    {
        return [$value, $limit];
    }
}
