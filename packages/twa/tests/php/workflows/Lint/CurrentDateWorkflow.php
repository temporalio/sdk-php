<?php

declare(strict_types=1);

namespace App\Lint;

use Carbon\Carbon;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CurrentDateWorkflow
{
    private const WHEN = 'tomorrow';

    #[WorkflowMethod]
    public function run()
    {
        $text = 'now';
        new \DateTimeImmutable();
        new \DateTimeImmutable(null);
        new \DateTimeImmutable('');
        new \DateTimeImmutable($text);
        new \DateTime(self::WHEN);
        new \DateTime('+' . '1 day');
        date_create('today');
        date_create_immutable('12:30');
        strtotime('25 December');
        Carbon::parse('first monday of january');
        new Carbon('Friday 10:00 +0200');
    }
}
