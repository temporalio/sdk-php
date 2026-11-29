<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Report;

use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Analysis\Status;
use Temporal\FeatureParity\Parity\Gap;
use Temporal\FeatureParity\Report\MarkdownReport;
use Temporal\FeatureParity\Spec\EnumValue;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\ItemKind;
use Temporal\FeatureParity\Spec\Rpc;

final class MarkdownReportTest extends TestCase
{
    public function testRendersSummaryAndGaps(): void
    {
        $items = [
            new Rpc('WorkflowService', 'Start', false),
            new Field('v1.A', 'A', 'a1', 'a1', false),
            new Field('v1.A', 'A', 'a2', 'a2', true),
            new EnumValue('v1.S', 'S', 'S_ON', ['ON', 'On'], false),
        ];
        $columns = [
            'php' => [
                'WorkflowService.Start' => Status::Covered,
                'v1.A.a1' => Status::Weak,
                'v1.A.a2' => Status::Engine,
                'v1.S.S_ON' => Status::Missing,
            ],
            'go' => [
                'WorkflowService.Start' => Status::Covered,
                'v1.A.a1' => Status::Covered,
                'v1.A.a2' => Status::Covered,
                'v1.S.S_ON' => Status::Covered,
            ],
        ];
        $gaps = [
            'php' => [
                new Gap(ItemKind::Field, 'v1.A.a1', ['go'], true, null),
                new Gap(ItemKind::Field, 'v1.B', ['go'], false, 3),
                new Gap(ItemKind::Field, 'v1.C.c1', [], true, null),
                new Gap(ItemKind::Enum, 'v1.S.S_ON', ['go'], false, null),
            ],
            'go' => [],
        ];

        $expected = <<<'MD'
            # Feature parity against temporalio/api

            - spec: `abc1234 2026-01-01`
            - php: `def5678 2026-01-02`
            - go: ``

            Cell: covered/scored, `~` weak (accessor found, owner type not in the same function), `engine` worker-side items that the core or RoadRunner engine handles (not scored).

            | kind | php | go |
            |---|---|---|
            | rpc | 1/1 ~0 engine 0 | 1/1 ~0 engine 0 |
            | field | 0/1 ~1 engine 1 | 2/2 ~0 engine 0 |
            | enum | 0/1 ~0 engine 0 | 1/1 ~0 engine 0 |

            ## Gaps in php

            Spec items that php does not use (`~` weak), when another SDK uses them or when php uses other members of the same message or enum.

            ### field, used by another SDK (2)

            - `v1.A.a1` ~: go
            - `v1.B` (all 3 unused): go

            ### field, used by no SDK (1)

            - `v1.C.c1` ~

            ### enum, used by another SDK (1)

            - `v1.S.S_ON`: go

            ## Gaps in go

            Spec items that go does not use (`~` weak), when another SDK uses them or when go uses other members of the same message or enum.

            MD;

        self::assertSame(
            $expected,
            (new MarkdownReport())->render(
                'temporalio/api',
                ['spec' => 'abc1234 2026-01-01', 'php' => 'def5678 2026-01-02', 'go' => ''],
                $items,
                $columns,
                $gaps,
            ),
        );
    }
}
