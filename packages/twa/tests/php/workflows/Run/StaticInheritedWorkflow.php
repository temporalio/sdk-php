<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class StaticInheritedRoot
{
    public static int $base = 1;
}

trait StaticInheritedPart
{
    public static string $part = 'p';
}

#[WorkflowInterface]
final class StaticInheritedWorkflow extends StaticInheritedRoot
{
    use StaticInheritedPart;

    #[WorkflowMethod('StaticInherited')]
    public function run()
    {
        yield Workflow::timer(1);

        return [self::$base, self::$part];
    }
}
