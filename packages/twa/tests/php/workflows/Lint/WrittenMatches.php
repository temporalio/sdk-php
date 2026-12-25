<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WrittenMatches
{
    private static array $matches = [];

    #[WorkflowMethod]
    public function run()
    {
        return preg_match('/a/', 'a', self::$matches);
    }
}
