<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Parity;

use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Analysis\Status;
use Temporal\FeatureParity\Parity\Gap;
use Temporal\FeatureParity\Parity\GapFinder;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\ItemKind;
use Temporal\FeatureParity\Spec\Rpc;

final class GapFinderTest extends TestCase
{
    public function testFindsGaps(): void
    {
        self::assertEquals(
            [
                new Gap(ItemKind::Rpc, 'WorkflowService.Signal', ['go'], false, null),
                new Gap(ItemKind::Field, 'v1.A.a2', ['go'], true, null),
                new Gap(ItemKind::Field, 'v1.B', ['go', 'java'], false, 2),
                new Gap(ItemKind::Field, 'v1.C.c1', ['go'], false, null),
                new Gap(ItemKind::Field, 'v1.A.a3', [], false, null),
            ],
            (new GapFinder())->find($this->items(), $this->columns(), 'php'),
        );
    }

    public function testCollapsedGapConcernsEveryMember(): void
    {
        $gap = new Gap(ItemKind::Field, 'v1.B', ['go'], false, 2);

        self::assertTrue($gap->concerns(new Field('v1.B', 'B', 'b2', 'b2', false)));
        self::assertFalse((new Gap(ItemKind::Field, 'v1.C.c1', ['go'], false, null))->concerns(new Field('v1.C', 'C', 'c2', 'c2', false)));
    }

    private function items(): array
    {
        return [
            new Rpc('WorkflowService', 'Signal', false),
            new Field('v1.A', 'A', 'a1', 'a1', false),
            new Field('v1.A', 'A', 'a2', 'a2', false),
            new Field('v1.A', 'A', 'a3', 'a3', false),
            new Field('v1.B', 'B', 'b1', 'b1', false),
            new Field('v1.B', 'B', 'b2', 'b2', false),
            new Field('v1.C', 'C', 'c1', 'c1', false),
            new Field('v1.D', 'D', 'd1', 'd1', false),
            new Field('v1.E', 'E', 'e1', 'e1', true),
        ];
    }

    private function columns(): array
    {
        return [
            'php' => [
                'WorkflowService.Signal' => Status::Missing,
                'v1.A.a1' => Status::Covered,
                'v1.A.a2' => Status::Weak,
                'v1.A.a3' => Status::Missing,
                'v1.B.b1' => Status::Missing,
                'v1.B.b2' => Status::Weak,
                'v1.C.c1' => Status::Weak,
                'v1.D.d1' => Status::Missing,
                'v1.E.e1' => Status::Engine,
            ],
            'go' => [
                'WorkflowService.Signal' => Status::Covered,
                'v1.A.a1' => Status::Covered,
                'v1.A.a2' => Status::Covered,
                'v1.A.a3' => Status::Weak,
                'v1.B.b1' => Status::Covered,
                'v1.B.b2' => Status::Missing,
                'v1.C.c1' => Status::Covered,
                'v1.D.d1' => Status::Missing,
                'v1.E.e1' => Status::Covered,
            ],
            'java' => [
                'WorkflowService.Signal' => Status::Missing,
                'v1.A.a1' => Status::Missing,
                'v1.A.a2' => Status::Missing,
                'v1.A.a3' => Status::Missing,
                'v1.B.b1' => Status::Covered,
                'v1.B.b2' => Status::Covered,
                'v1.C.c1' => Status::Missing,
                'v1.D.d1' => Status::Weak,
                'v1.E.e1' => Status::Missing,
            ],
        ];
    }
}
