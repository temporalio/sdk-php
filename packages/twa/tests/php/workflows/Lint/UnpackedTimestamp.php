<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedTimestamp
{
    private const ARGS = ['Y', 0];

    #[WorkflowMethod]
    public function run()
    {
        return [gmdate(...['Y', 0]), gmdate(...self::ARGS)];
    }
}
